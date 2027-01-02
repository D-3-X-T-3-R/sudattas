import { fetchApiEnvelope } from "@/lib/api-envelope";

export interface ActiveCouponRow {
  couponId: string;
  code: string;
  /** "percentage" | "fixed_amount" */
  discountType: string;
  discountValue: number;
  minOrderValuePaise?: number | null;
  /** Percentage coupons only: the most one order can save. */
  maxDiscountPaise?: number | null;
  firstOrderOnly?: boolean;
  /** Loyalty coupons: delivered orders the account needs. */
  minDeliveredOrders?: number | null;
  /** RFC3339; absent if the coupon never expires. */
  endsAt?: string | null;
}

/** Currently-usable coupons for the "Available offers" list on the bag page — no code required
 * up front. Backend already filters to active/in-window/not-exhausted coupons this account
 * may use; this doesn't re-check per-cart scope, which is still enforced for real on apply. */
export async function fetchActiveCoupons(): Promise<ActiveCouponRow[]> {
  return fetchApiEnvelope<ActiveCouponRow[]>("/api/checkout/active-coupons", { cache: "no-store" });
}
