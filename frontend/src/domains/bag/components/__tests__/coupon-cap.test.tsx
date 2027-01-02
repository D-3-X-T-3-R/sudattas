import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { OrderSummaryPanel } from "@/domains/bag/components/order-summary-panel";
import { couponAudienceLabel, couponDiscountLabel } from "@/lib/coupon-label";

const offer = {
  couponId: "1", code: "SAVE20", discountType: "percentage", discountValue: 20,
  minOrderValuePaise: 200_000, maxDiscountPaise: 100_000,
};

function panel(appliedCouponCode: string | null) {
  const noop = () => {};
  return (
    <OrderSummaryPanel
      checkoutRef={null} cartSubtotal={10_000} cartCount={1} shippingAmount={0} shippingQuoted shippingLoading={false}
      couponInput="" onCouponInputChange={noop} onApplyCoupon={noop} onRemoveCoupon={noop} onCheckout={noop} onlinePayment onPayOnline={noop}
      discountAmount={appliedCouponCode ? 1000 : 0} appliedCouponCode={appliedCouponCode}
      activeOffers={[offer]} onSelectOffer={noop}
    >{null}</OrderSummaryPanel>
  );
}

it("describes percentage, capped and fixed coupons", () => {
  expect(couponDiscountLabel(offer)).toBe("20% off, up to ₹1,000");
  expect(couponDiscountLabel({ ...offer, maxDiscountPaise: null })).toBe("20% off");
  expect(couponDiscountLabel({ ...offer, maxDiscountPaise: 99_950 })).toBe("20% off, up to ₹999.50");
  expect(couponDiscountLabel({ discountType: "fixedamount", discountValue: 50_000 })).toBe("₹500 off");
});

it("describes who a coupon is for", () => {
  expect(couponAudienceLabel(offer)).toBeNull();
  expect(couponAudienceLabel({ firstOrderOnly: true })).toBe("First order only");
  expect(couponAudienceLabel({ minDeliveredOrders: 5 })).toBe("After 5 delivered orders");
});

it("shows the cap in the offers list and once the coupon is applied", async () => {
  const user = userEvent.setup();
  const { rerender } = render(panel(null));
  await user.click(screen.getByRole("button", { name: "Check offers" }));
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText("20% off, up to ₹1,000")).toBeInTheDocument();
  expect(within(dialog).getByText("on orders above ₹2,000")).toBeInTheDocument();
  await user.keyboard("{Escape}");

  rerender(panel("SAVE20"));
  expect(within(screen.getByRole("region", { name: "Coupon" })).getByText("20% off, up to ₹1,000")).toBeInTheDocument();
});
