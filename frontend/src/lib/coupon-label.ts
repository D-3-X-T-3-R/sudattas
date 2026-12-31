import { formatInrFromPaise } from "@/lib/money";

/** "₹1,000" rather than "₹1,000.00"; paise appear only when there are any. */
export function shortRupees(paise: number): string {
  return formatInrFromPaise(paise).replace(/\.00$/, "");
}

/** Who a coupon is for, such as "First order only"; null when anyone can use it. */
export function couponAudienceLabel(coupon: {
  firstOrderOnly?: boolean | null;
  minDeliveredOrders?: number | null;
}): string | null {
  if (coupon.firstOrderOnly) return "First order only";
  if (!coupon.minDeliveredOrders) return null;
  return `After ${coupon.minDeliveredOrders} delivered ${coupon.minDeliveredOrders === 1 ? "order" : "orders"}`;
}

/** The status to show an admin: an active coupon past its end date no longer works, so it reads "expired". */
export function couponStatusLabel(coupon: { status: string; endsAt?: string | null }, now = Date.now()): string {
  const ended = !!coupon.endsAt && new Date(coupon.endsAt).getTime() < now;
  return coupon.status === "active" && ended ? "expired" : coupon.status;
}

/** What a coupon gives, such as "20% off, up to ₹1,000". */
export function couponDiscountLabel(coupon: {
  discountType: string;
  discountValue: number;
  maxDiscountPaise?: number | null;
}): string {
  if (coupon.discountType !== "percentage") return `${shortRupees(coupon.discountValue)} off`;
  const cap = coupon.maxDiscountPaise ? `, up to ${shortRupees(coupon.maxDiscountPaise)}` : "";
  return `${coupon.discountValue}% off${cap}`;
}
