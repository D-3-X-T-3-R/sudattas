import { expect, test, type Page } from "@playwright/test";
import { installCommerceMocks, prepareAuthenticatedBag } from "./helpers/journey-commerce-mocks";

const envelope = (data: unknown) => ({ ok: true, data, errorCode: null, message: null, fieldErrors: null, retryable: false });

async function mockUnpaidOrder(page: Page, state = "payable", secondsLeft = 1500) {
  const calls = { pay: 0, cancel: 0 };
  // The customer closes the first payment window, then pays in the second one.
  await page.addInitScript(() => {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const w = window as any;
    w.Razorpay = class {
      constructor(private options: { order_id: string; modal: { ondismiss: () => void }; handler: (r: unknown) => void }) {}
      open() {
        if (location.pathname === "/bag") this.options.modal.ondismiss();
        else this.options.handler({ razorpay_payment_id: "pay_1", razorpay_order_id: this.options.order_id, razorpay_signature: "sig" });
      }
      on() {}
    };
  });
  await page.route("**/api/checkout/pay-order**", async (route) => {
    const isPay = route.request().method() === "POST";
    if (isPay) calls.pay += 1;
    await route.fulfill({
      json: envelope(isPay
        ? {
            paymentIntent: { razorpayOrderId: "order_mock_1", razorpayKeyId: "key", orderId: "9001", amountPaise: "4500", currency: "INR" },
            holdSecondsLeft: secondsLeft,
            idempotency: { verifyKey: "v" },
          }
        : { orderId: "9001", state, secondsLeft, payableUntil: null }),
    });
  });
  await page.route("**/api/account/orders/9001/cancel", async (route) => {
    calls.cancel += 1;
    await route.fulfill({ json: envelope({ orderId: "9001", statusId: "9" }) });
  });
  return calls;
}

test("a closed payment window keeps the order, and Pay now finishes the same one", async ({ page }) => {
  const mocks = await installCommerceMocks(page);
  const calls = await mockUnpaidOrder(page);
  await prepareAuthenticatedBag(page, mocks);
  await page.getByRole("button", { name: /checkout/i }).filter({ visible: true }).first().click();

  await expect(page).toHaveURL(/\/checkout\/failed\?orderId=9001/);
  await expect(page.getByText("Unpaid order 9001")).toBeVisible();
  await expect(page.getByText(/holding your items for another 25 minutes/)).toBeVisible();
  await page.getByRole("button", { name: "Pay now" }).click();

  await expect(page).toHaveURL(/\/checkout\/success\?orderId=9001&payment=paid/);
  expect(calls.pay).toBe(1);
  expect(mocks.placeOrderCalls).toBe(1);
});

test("cancelling an unpaid order returns to the bag", async ({ page }) => {
  const mocks = await installCommerceMocks(page);
  const calls = await mockUnpaidOrder(page);
  mocks.setAuthenticated(true);
  await page.goto("/checkout/failed?orderId=9001");
  await page.getByRole("button", { name: "Cancel order" }).click();
  await expect(page).toHaveURL(/\/bag$/);
  expect(calls.cancel).toBe(1);
});

test("an ended hold sends the customer to their bag", async ({ page }) => {
  await installCommerceMocks(page);
  await mockUnpaidOrder(page, "released", 0);
  await page.goto("/checkout/failed?orderId=9001");
  await expect(page.getByRole("heading", { name: "The hold on your items has ended" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Pay now" })).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Go to bag" })).toHaveAttribute("href", "/bag");
});
