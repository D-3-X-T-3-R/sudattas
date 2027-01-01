type StatusNameById = Map<string, string>;

export type ShipmentLike = {
  status?: string | null;
  shiprocketStatusId?: string | null;
  shiprocketStatusLabel?: string | null;
};

export type PaymentIntentLike = {
  status?: string | null;
};

function normalize(raw?: string | null): string {
  return (raw ?? "").trim().toLowerCase();
}

export function canonicalOrderStatusName(statusName?: string | null): string {
  const normalized = normalize(statusName);
  if (!normalized) return "unknown";
  if (normalized === "processing") return "processing order";
  return normalized;
}

export function statusNameFromId(
  statusId: string | undefined,
  statusNameById: StatusNameById
): string {
  if (!statusId) return "unknown";
  return canonicalOrderStatusName(statusNameById.get(statusId));
}

export function deriveOrderUiState(statusName?: string | null): string {
  const name = canonicalOrderStatusName(statusName);
  if (name.includes("cancel")) return "cancelled";
  if (name.includes("deliver")) return "delivered";
  if (name.includes("ship") || name.includes("transit")) return "shipped";
  if (name.includes("confirm") || name.includes("process")) return "processing";
  if (name.includes("pending") || name.includes("active_sale")) return "pending";
  return name;
}

export function normalizePaymentState(rawStatus?: string | null): string {
  const status = normalize(rawStatus);
  if (!status) return "pending";
  // The backend also sends this without the underscore.
  if (/needs_?review/.test(status)) return "needs_review";
  if (status.includes("refunded")) return "refunded";
  if (status.includes("captured") || status.includes("processed") || status.includes("paid")) {
    return "paid";
  }
  if (status.includes("failed")) return "failed";
  if (status.includes("verified")) return "verified";
  return status;
}

export function derivePaymentStateFromIntents(intents: PaymentIntentLike[]): string {
  if (!intents.length) return "not_started";
  const normalized = intents.map((intent) => normalizePaymentState(intent.status));
  if (normalized.includes("needs_review")) return "needs_review";
  if (normalized.includes("refunded")) return "refunded";
  if (normalized.includes("paid")) return "paid";
  if (normalized.includes("failed")) return "failed";
  if (normalized.includes("verified")) return "verified";
  return normalized[0] ?? "pending";
}

/** The backend's shipment status, which it works out from Shiprocket's status number. */
const SHIPMENT_STATES: Record<string, string> = {
  picked_up: "in_transit",
  in_transit: "in_transit",
  delayed: "in_transit",
  out_for_delivery: "out_for_delivery",
  delivered: "delivered",
  rto_initiated: "issue",
  rto_delivered: "issue",
  cancelled: "issue",
  lost: "issue",
  failed: "issue",
};

/** A missed delivery attempt: the backend says "failed", but the courier still has the parcel. */
const MISSED_DELIVERY = "21";

function shipmentState(shipment: ShipmentLike): string {
  if (shipment.shiprocketStatusId?.trim() === MISSED_DELIVERY) return "in_transit";
  return SHIPMENT_STATES[normalize(shipment.status)] ?? "pending";
}

/** One state for the whole order. Never read the courier's wording: "undelivered" has "delivered" in it. */
export function deriveShipmentState(shipments: ShipmentLike[]): string {
  if (!shipments.length) return "not_shipped";
  const states = shipments.map(shipmentState);
  const order = ["delivered", "issue", "out_for_delivery", "in_transit"];
  return order.find((state) => states.includes(state)) ?? "pending";
}
