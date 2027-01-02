/**
 * Next statuses an admin may pick. `update_order` in core_operations enforces the same rules:
 * the dropdown only changes the label, so anything that moves stock or money is left out.
 * - Cancelling goes through "Cancel order", which returns the stock and refunds the customer.
 * - "refunded" is set when the money is actually returned.
 * - "confirmed" is set when the payment arrives, or by "Mark paid" on an order under review.
 */
const TARGETS_BY_CURRENT: Record<string, string[]> = {
  active_sale: ["needs_review"],
  pending: ["needs_review"],
  confirmed: ["processing"],
  processing: ["shipped"],
  shipped: ["delivered"],
  partially_cancelled: ["processing", "shipped"],
  needs_review: ["pending"],
};

function normalizeStatusName(name: string): string {
  return name.trim().toLowerCase();
}

/** The current status plus the ones it may change to. */
export function filterStatusesForTransition<T extends { statusId: string; statusName: string }>(
  statuses: T[],
  currentStatusName: string
): T[] {
  const current = normalizeStatusName(currentStatusName);
  const allowed = new Set([current, ...(TARGETS_BY_CURRENT[current] ?? [])]);
  return statuses.filter((s) => allowed.has(normalizeStatusName(s.statusName)));
}
