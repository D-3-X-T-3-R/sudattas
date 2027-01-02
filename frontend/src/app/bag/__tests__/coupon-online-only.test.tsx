import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import BagPage from "@/app/bag/page";

const runCheckout = vi.hoisted(() => vi.fn());
const estimates = vi.hoisted(() => [] as (string | undefined)[]);
const store = vi.hoisted(() => ({
  cartLines: [{ id: "1", qty: 1, product: { id: "p1", name: "Amber Saree", slug: "amber", price: 5000, pricePaise: 500_000, images: [], sizes: [] } }],
  cartLoading: false, wishlist: [], decCart: () => {}, incCart: () => {}, removeCart: () => {}, toggleWish: () => {}, addToCart: () => {},
}));

vi.mock("next/navigation", () => ({ useRouter: () => ({ push: vi.fn() }) }));
vi.mock("next-auth/react", () => ({ useSession: () => ({ status: "authenticated" }) }));
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
vi.mock("@/context/storefront-context", () => ({ useStorefront: () => store }));
vi.mock("@/context/storefront-login-context", () => ({ useStorefrontLogin: () => ({ openLogin: vi.fn() }) }));
vi.mock("@/hooks/use-razorpay-checkout", () => ({ useRazorpayCheckout: () => ({ paymentMessage: null, paymentError: false, paymentLoading: false, runCheckout }) }));
vi.mock("@/domains/bag/components/bag-content", () => ({ BagContent: () => null }));
vi.mock("@/lib/active-coupons", () => ({ fetchActiveCoupons: async () => [] }));
vi.mock("@/lib/coupon-validation", () => ({ validateCouponCode: async () => ({ isValid: true, reason: "OK" }) }));
vi.mock("@/lib/api-envelope", () => ({
  ApiEnvelopeError: class extends Error {},
  fetchApiEnvelope: async (url: string, init?: RequestInit) => {
    if (url.includes("addresses")) return [{ shippingAddressId: "a1", isDefault: true, country: "India", stateRegion: "WB", city: "Kolkata", postalCode: "700001" }];
    const { couponCode } = JSON.parse(String(init?.body)) as { couponCode?: string };
    estimates.push(couponCode);
    return { shippingAmountPaise: "0", quoteAvailable: true, note: null, orderTotalPaise: "0", itemSubtotalPaise: couponCode ? "450000" : "500000" };
  },
}));

beforeEach(() => {
  runCheckout.mockClear();
  estimates.length = 0;
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} unobserve() {} });
  vi.stubGlobal("fetch", async () => ({ json: async () => ({ sizes: [] }) }));
});

it("takes the coupon off for cash on delivery and restores it for online payment", async () => {
  const user = userEvent.setup();
  render(<BagPage />);
  await user.click(await screen.findByRole("button", { name: "Add coupon" }));
  await user.type(screen.getByLabelText("Coupon code"), "SAVE10");
  await user.click(screen.getByRole("button", { name: "Apply" }));
  expect(await screen.findByText("Coupon discount")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Cash on delivery" }));
  expect(screen.queryByText("Coupon discount")).not.toBeInTheDocument();
  const coupon = screen.getByRole("region", { name: "Coupon" });
  expect(coupon).toHaveTextContent("“SAVE10” removed. Coupons work with online payment only.");
  await waitFor(() => expect(estimates.at(-1)).toBeUndefined());
  await user.click(screen.getByRole("button", { name: "Proceed To Checkout" }));
  await waitFor(() => expect(runCheckout).toHaveBeenLastCalledWith(expect.objectContaining({ paymentMode: "cod", couponCode: undefined })));

  await user.click(within(coupon).getByRole("button", { name: "Pay online" }));
  expect(screen.getByRole("button", { name: "Pay online" })).toHaveFocus();
  expect(await screen.findByText("Coupon discount")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Proceed To Checkout" }));
  await waitFor(() => expect(runCheckout).toHaveBeenLastCalledWith(expect.objectContaining({ paymentMode: "prepaid", couponCode: "SAVE10" })));
});
