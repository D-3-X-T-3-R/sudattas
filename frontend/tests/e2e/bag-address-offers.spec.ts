import { expect, test } from "@playwright/test";
import { installCommerceMocks, prepareAuthenticatedBag } from "./helpers/journey-commerce-mocks";

test("bag address and offer dialogs stay bounded on mobile", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const mocks = await installCommerceMocks(page);
  const envelope = (data: unknown) => ({ ok: true, data, errorCode: null, message: null, fieldErrors: null, retryable: false });
  await page.route("**/api/account/addresses", route => route.fulfill({ json: envelope(Array.from({ length: 20 }, (_, i) => ({
    shippingAddressId: `address-${i}`, recipientName: `Recipient ${i + 1}`, phoneNumber: "9876543210", isDefault: i === 0,
    country: "India", stateRegion: "Karnataka", city: "Bengaluru", postalCode: "560001", road: `Road ${i + 1}`,
  }))) }));
  await page.route("**/api/checkout/active-coupons", route => route.fulfill({ json: envelope(Array.from({ length: 20 }, (_, i) => ({
    couponId: `coupon-${i}`, code: `OFFER${i + 1}`, discountType: "percentage", discountValue: 10,
  }))) }));
  await prepareAuthenticatedBag(page, mocks);
  const consent = page.getByRole("button", { name: "Necessary only", exact: true });
  if (await consent.isVisible()) await consent.click();

  const card = page.getByRole("button", { name: "Select Amber Saree", exact: true }).locator("..");
  await expect(card.locator("img")).toHaveCount(1);
  const image = await card.locator("img").boundingBox();
  const select = await page.getByRole("button", { name: "Select Amber Saree", exact: true }).boundingBox();
  expect(image).toBeTruthy();
  expect(select).toBeTruthy();
  expect(select!.y + select!.height).toBeLessThanOrEqual(image!.y);
  await expect(page.getByRole("button", { name: "Remove Amber Saree from bag" })).toHaveCSS("color", "rgb(122, 31, 43)");

  await page.getByRole("button", { name: "Change", exact: true }).click();
  const list = page.getByRole("region", { name: "Saved addresses" });
  await expect(list.locator(".address-picker-card")).toHaveCount(20);
  const geometry = await list.evaluate(element => {
    const bounds = element.getBoundingClientRect();
    return { top: bounds.top, bottom: bounds.bottom, height: bounds.height, scrollHeight: element.scrollHeight,
      cards: Array.from(element.querySelectorAll(".address-picker-card")).slice(0, 3).map(card => {
        const rect = card.getBoundingClientRect(); return { top: rect.top, bottom: rect.bottom };
      }) };
  });
  expect(geometry.scrollHeight).toBeGreaterThan(geometry.height);
  expect(geometry.cards[1].bottom).toBeLessThanOrEqual(geometry.bottom);
  expect(geometry.cards[2].top).toBeLessThan(geometry.bottom);
  expect(geometry.cards[2].bottom).toBeGreaterThan(geometry.bottom);
  await list.evaluate(element => { element.scrollTop = element.scrollHeight; });
  await expect.poll(() => list.evaluate(element => element.scrollTop)).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Close", exact: true }).click();

  await page.getByRole("button", { name: "Cash on Delivery", exact: true }).click();
  await expect(page.getByRole("button", { name: "Cash on Delivery", exact: true })).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Check offers", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Check offers" });
  await expect(dialog.getByText("OFFER20", { exact: false })).toBeAttached();
  expect(await dialog.locator(".overflow-y-auto").evaluate(element => element.scrollHeight > element.clientHeight)).toBe(true);
  await dialog.getByRole("button", { name: "Close", exact: true }).click();

  await page.route("**/api/locations/pincode/560001", route => route.fulfill({ json: {
    state: "Karnataka", city: "Bangalore", cities: ["Bangalore"],
  } }));
  await page.goto("/profile");
  await page.getByRole("button", { name: "Addresses", exact: true }).click();
  await expect(page.getByLabel("Recipient name", { exact: true })).toHaveCount(0);
  const profileHeader = page.locator(".profile-account-header");
  const addAddress = page.getByRole("button", { name: "Add address", exact: true });
  const headerBefore = await profileHeader.boundingBox();
  const addBefore = await addAddress.boundingBox();
  const dock = await page.getByRole("navigation", { name: "Mobile utilities" }).boundingBox();
  expect(addBefore!.y + addBefore!.height).toBeLessThan(dock!.y);
  await page.locator(".profile-mobile-content").evaluate(element => { element.scrollTop = element.scrollHeight; });
  expect((await profileHeader.boundingBox())!.y).toBe(headerBefore!.y);
  expect((await addAddress.boundingBox())!.y).toBe(addBefore!.y);
  expect(await page.locator(".profile-mobile-content").evaluate(element => element.scrollTop)).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Add address", exact: true }).click();
  const addressDialog = page.getByRole("dialog", { name: "Add address", exact: true });
  await addressDialog.getByLabel("Phone number", { exact: true }).fill("9".repeat(30));
  await expect(addressDialog.getByLabel("Phone number", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await expect(addressDialog.getByText(/10 to 15 digits/)).toHaveCSS("color", "rgb(122, 31, 43)");
  await addressDialog.getByLabel("Recipient name", { exact: true }).fill("Asha");
  await addressDialog.getByLabel("Road / street", { exact: true }).fill("Main road");
  await addressDialog.getByRole("button", { name: "Save address", exact: true }).click();
  await expect(addressDialog.getByLabel("Phone number", { exact: true })).toBeFocused();
  await expect(addressDialog.getByLabel("Recipient name", { exact: true })).toHaveAttribute("aria-invalid", "false");
  await expect(addressDialog.getByText("Enter a six-digit pincode.")).toBeVisible();
  await addressDialog.getByLabel("Pincode", { exact: true }).fill("560001");
  await expect(addressDialog.getByLabel("State / region", { exact: true })).toHaveValue("Karnataka");
  await expect(addressDialog.getByLabel("City", { exact: true })).toHaveValue("Bangalore");
  await addressDialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).first().click();
  const editDialog = page.getByRole("dialog", { name: "Edit address", exact: true });
  await expect(editDialog).toBeVisible();
  await expect(editDialog.getByLabel("City", { exact: true })).toHaveValue("Bengaluru");
  await editDialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: "Support", exact: true }).click();
  await page.getByRole("button", { name: "Create support email draft", exact: true }).click();
  await expect(page.getByLabel("Support message")).toBeFocused();
  expect(await page.getByLabel("Support message").evaluate((element: HTMLTextAreaElement) => element.checkValidity())).toBe(false);
});

test("desktop bag keeps selection controls clear and animates payment changes", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  const mocks = await installCommerceMocks(page);
  await prepareAuthenticatedBag(page, mocks);
  const consent = page.getByRole("button", { name: "Necessary only", exact: true });
  if (await consent.isVisible()) await consent.click();
  const select = page.getByRole("button", { name: "Select Amber Saree", exact: true });
  await expect(select.locator("..").locator("img")).toHaveCount(1);
  const image = await select.locator("..").locator("img").boundingBox();
  const checkbox = await select.boundingBox();
  expect(checkbox!.x).toBeGreaterThanOrEqual(image!.x + image!.width);
  const prepaid = page.getByRole("button", { name: "Prepaid", exact: true });
  const cod = page.getByRole("button", { name: "Cash on Delivery", exact: true });
  const indicator = prepaid.locator("..").locator("[data-sliding-tab-indicator]");
  const before = await indicator.boundingBox();
  await cod.click();
  await expect(cod).toHaveAttribute("aria-pressed", "true");
  await expect.poll(async () => (await indicator.boundingBox())!.x).toBeGreaterThan(before!.x);
  await expect.poll(async () => {
    const marker = await indicator.boundingBox();
    const button = await cod.boundingBox();
    return Math.abs(marker!.x - button!.x) < 1 && Math.abs(marker!.width - button!.width) < 1;
  }).toBe(true);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await prepaid.click();
  await expect(prepaid).toHaveAttribute("aria-pressed", "true");
  expect(await indicator.evaluate(element => element.getAnimations().filter(animation => animation.playState === "running").length)).toBe(0);
});
