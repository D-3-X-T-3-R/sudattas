/** Rules for orders that were placed but not paid yet. Their stock is held until the payment intent expires. */

export type CheckoutPaymentIntentRow = {
  intentId?: string;
  razorpayOrderId: string;
  razorpayKeyId?: string | null;
  orderId: string;
  amountPaise: string;
  currency?: string | null;
  status: string;
  expiresAt?: string | null;
};

export type UnpaidOrderState =
  | "payable"
  | "confirming"
  | "needs_review"
  | "paid"
  | "released"
  | "unavailable";

/** Too little time to finish a payment, so treat the hold as over. */
const MIN_SECONDS_TO_PAY = 30;

const ACTIVE_STATUSES = new Set(["pending", "clientverified", "needsreview"]);

/** The backend sends both `needs_review` and `needsreview`. */
function statusKey(status?: string | null): string {
  return (status ?? "").toLowerCase().replace(/[^a-z]/g, "");
}

export function isValidRazorpayOrderId(value: string | null | undefined): value is string {
  return typeof value === "string" && value.trim().startsWith("order_");
}

/** Accepts ISO dates and the backend's `2026-12-29 08:02:00 UTC`. */
export function parseBackendTime(raw?: string | null): number {
  const value = (raw ?? "").trim().replace(/^(\d{4}-\d{2}-\d{2}) /, "$1T").replace(/ ?UTC$/, "Z");
  return Date.parse(value);
}

export function holdSecondsLeft(expiresAt?: string | null, now = Date.now()): number | null {
  const end = parseBackendTime(expiresAt);
  return Number.isNaN(end) ? null : Math.max(0, Math.floor((end - now) / 1000));
}

export function pickCheckoutPaymentIntent<T extends CheckoutPaymentIntentRow>(
  orderId: string,
  intents: T[] | undefined
): T | null {
  const usable = (intents ?? [])
    .filter((row) => row?.orderId === orderId && isValidRazorpayOrderId(row.razorpayOrderId))
    .sort((a, b) => (Number.parseInt(b.intentId ?? "", 10) || 0) - (Number.parseInt(a.intentId ?? "", 10) || 0));
  return usable.find((row) => ACTIVE_STATUSES.has(statusKey(row.status))) ?? usable[0] ?? null;
}

export function resolveUnpaidOrder(
  order: { statusName?: string | null; paymentMethod?: string | null },
  intents: Array<{ status: string; expiresAt?: string | null }>,
  now = Date.now()
): { state: UnpaidOrderState; secondsLeft: number; payableUntil: string | null } {
  const result = (state: UnpaidOrderState, secondsLeft = 0, payableUntil: string | null = null) => ({
    state,
    secondsLeft,
    payableUntil,
  });
  const orderStatus = (order.statusName ?? "").trim().toLowerCase();
  const statuses = intents.map((intent) => statusKey(intent.status));

  if (statuses.includes("needsreview")) return result("needs_review");
  if (statuses.includes("processed")) {
    return result(/cancel|refund/.test(orderStatus) ? "unavailable" : "paid");
  }
  if (orderStatus === "cancelled") return result("released");
  if (statuses.includes("clientverified")) return result("confirming");

  const pending = intents.find((intent) => statusKey(intent.status) === "pending");
  const awaitingPayment = orderStatus === "pending" || orderStatus === "active_sale";
  const isCod = (order.paymentMethod ?? "").trim().toLowerCase() === "cod";
  if (!pending || !awaitingPayment || isCod) return result("unavailable");

  const secondsLeft = holdSecondsLeft(pending.expiresAt, now) ?? 0;
  if (secondsLeft < MIN_SECONDS_TO_PAY) return result("released");
  return result("payable", secondsLeft, new Date(parseBackendTime(pending.expiresAt)).toISOString());
}

/** "1 minute", "23 minutes", "about 5 hours" */
export function formatHoldTime(seconds: number): string {
  const minutes = Math.max(1, Math.ceil(seconds / 60));
  if (minutes >= 90) return `about ${Math.round(minutes / 60)} hours`;
  return minutes === 1 ? "1 minute" : `${minutes} minutes`;
}
