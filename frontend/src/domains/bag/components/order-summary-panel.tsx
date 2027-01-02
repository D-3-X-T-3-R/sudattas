import { INR } from "@/lib/constants";
import type { ReactNode, Ref } from "react";
import { Lock } from "lucide-react";
import type { ActiveCouponRow } from "@/lib/active-coupons";
import { couponDiscountLabel } from "@/lib/coupon-label";
import { Card } from "@/components/ui/card";
import { CouponsOnlineOnly } from "@/domains/bag/components/coupons-online-only";
import { CouponCodeField } from "@/domains/bag/components/coupon-code-field";
import { AvailableOffersList } from "@/domains/bag/components/available-offers-list";
import { Button } from "@/components/ui/button";

type OrderSummaryPanelProps = {
  /** Delivery and payment choices, shown above the totals in the same panel. */
  children: ReactNode;
  checkoutRef: Ref<HTMLDivElement>;
  cartSubtotal: number;
  cartCount: number;
  shippingAmount: number;
  /** False until shipping has really been worked out, so 0 is never mistaken for free. */
  shippingQuoted: boolean;
  shippingLoading: boolean;
  shippingNote?: string | null;
  shippingError?: boolean;
  paymentMessage?: string | null;
  paymentError?: boolean;
  discountAmount?: number;
  /** Coupons work with online payment only. */
  onlinePayment: boolean;
  onPayOnline: () => void;
  couponInput: string;
  onCouponInputChange: (value: string) => void;
  appliedCouponCode?: string | null;
  couponMessage?: string | null;
  couponApplying?: boolean;
  onApplyCoupon: () => void;
  onRemoveCoupon: () => void;
  activeOffers?: ActiveCouponRow[];
  offersLoading?: boolean;
  onSelectOffer?: (code: string) => void;
  checkoutLoading?: boolean;
  onCheckout: () => void;
};

function ShippingValue({ amount, quoted, loading }: { amount: number; quoted: boolean; loading: boolean }) {
  if (loading) return <span className="text-[var(--color-ink)]">Calculating...</span>;
  if (amount > 0) return <span className="text-[var(--color-ink)]">{INR.format(amount)}</span>;
  if (!quoted) return <span className="text-[var(--color-muted)]">&mdash;</span>;
  return (
    <span className="rounded-[var(--radius-sm)] bg-[rgba(var(--color-gold-rgb),0.24)] px-2 py-0.5 font-semibold text-[var(--color-green)]">
      Free
    </span>
  );
}

export function OrderSummaryPanel({
  children,
  checkoutRef,
  cartSubtotal,
  cartCount,
  shippingAmount,
  shippingQuoted,
  shippingLoading,
  shippingNote,
  shippingError = false,
  paymentMessage,
  paymentError = false,
  discountAmount = 0,
  onlinePayment,
  onPayOnline,
  couponInput,
  onCouponInputChange,
  appliedCouponCode,
  couponMessage,
  couponApplying = false,
  onApplyCoupon,
  onRemoveCoupon,
  activeOffers = [],
  offersLoading = false,
  onSelectOffer,
  checkoutLoading = false,
  onCheckout,
}: OrderSummaryPanelProps) {
  const appliedOffer = activeOffers.find((offer) => offer.code === appliedCouponCode);
  const totalAmount = Math.max(0, cartSubtotal - discountAmount + shippingAmount);

  return (
    <Card className="min-w-0 divide-y divide-[var(--color-line)] p-0 *:p-4 lg:sticky lg:top-[calc(var(--site-header-h)+1rem)] lg:*:px-6">
      {children}

      {onlinePayment ? <CouponCodeField
        value={couponInput}
        onChange={onCouponInputChange}
        appliedCouponCode={appliedCouponCode}
        appliedDetail={appliedOffer ? couponDiscountLabel(appliedOffer) : null}
        message={couponMessage}
        applying={couponApplying}
        onApply={onApplyCoupon}
        onRemove={onRemoveCoupon}
        offers={onSelectOffer ? (
          <AvailableOffersList
            offers={activeOffers}
            isLoading={offersLoading}
            appliedCouponCode={appliedCouponCode}
            onSelect={onSelectOffer}
          />
        ) : null}
      /> : (
        <CouponsOnlineOnly removedCode={appliedCouponCode} disabled={checkoutLoading} onPayOnline={onPayOnline} />
      )}

      <section aria-labelledby="bag-summary-heading">
        <h2 id="bag-summary-heading" className="text-base font-semibold text-[var(--color-ink)]">Order summary</h2>
        <div className="mt-2 space-y-2 text-sm tabular-nums">
          <div className="flex items-center justify-between gap-3">
            <span className="text-[var(--color-muted)]">Subtotal ({cartCount} {cartCount === 1 ? "item" : "items"})</span>
            <span className="text-[var(--color-ink)]">{INR.format(cartSubtotal)}</span>
          </div>
          {discountAmount > 0 ? (
            <div className="flex items-center justify-between gap-3">
              <span className="text-[var(--color-muted)]">Coupon discount</span>
              <span className="text-[var(--color-green)]">&minus;{INR.format(discountAmount)}</span>
            </div>
          ) : null}
          <div className="flex items-center justify-between gap-3">
            <span className="text-[var(--color-muted)]">Shipping</span>
            <ShippingValue amount={shippingAmount} quoted={shippingQuoted} loading={shippingLoading} />
          </div>
          {shippingNote ? <p data-error={shippingError} role={shippingError ? "alert" : "status"} className="text-xs leading-relaxed text-[var(--color-muted)]">{shippingNote}</p> : null}
          <div className="flex items-baseline justify-between gap-3 pt-2">
            <span className="text-base font-semibold text-[var(--color-ink)]">Total</span>
            <span className="text-xl font-semibold text-[var(--color-green)]">{INR.format(totalAmount)}</span>
          </div>
          {paymentMessage ? <p data-error={paymentError} role={paymentError ? "alert" : "status"} className="text-sm leading-relaxed text-[var(--color-muted)]">{paymentMessage}</p> : null}
        </div>

        <div ref={checkoutRef} className="mt-4">
          <Button
            type="button"
            onClick={onCheckout}
            disabled={checkoutLoading || cartCount === 0}
            aria-busy={checkoutLoading}
            size="lg" className="w-full"
          >
            {checkoutLoading ? "Processing..." : "Proceed To Checkout"}
          </Button>
        </div>
        <p className="mt-3 flex items-center justify-center gap-1.5 text-xs text-[var(--color-muted)]">
          <Lock className="h-3.5 w-3.5" aria-hidden="true" />
          Secure payment
        </p>
      </section>
    </Card>
  );
}
