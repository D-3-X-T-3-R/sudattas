import type { AccountOrderDetailPayload, AccountOrderDetailRow, AccountOrderRow } from "@/domains/profile/order-types";

type TrackingStepState = "done" | "current" | "pending";
type RefundTrackingState = "none" | "initiated" | "processed" | "failed";
export type CourierTrackingStep = { label: string; at?: string; location?: string };

export function formatOrderDateShort(raw: string): string {
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString("en-IN", { day: "2-digit", month: "short", year: "numeric" });
}

export function fulfillmentTrackingSteps(fulfillmentState: string | undefined): { label: string; step: TrackingStepState }[] {
  const f = (fulfillmentState ?? "").toLowerCase();
  const delivered = f.includes("delivered");
  const shipped = delivered || f.includes("transit") || f.includes("out_for_delivery") || (f.includes("shipped") && !f.includes("not_shipped"));
  return [
    { label: "Placed", step: "done" },
    { label: "Shipped", step: delivered ? "done" : shipped ? "current" : "pending" },
    { label: "Delivered", step: delivered ? "done" : "pending" },
  ];
}

/** Normalized steps for the storefront; also accepts common Shiprocket-style keys on each object. */
export function parseShipmentTrackingJson(raw: string | null | undefined): CourierTrackingStep[] {
  if (!raw?.trim()) return [];
  try {
    const data = JSON.parse(raw) as unknown;
    if (!Array.isArray(data)) return [];
    const out: CourierTrackingStep[] = [];
    for (const row of data) {
      if (!row || typeof row !== "object") continue;
      const o = row as Record<string, unknown>;
      const labelRaw =
        (typeof o.label === "string" && o.label) ||
        (typeof o.activity === "string" && o.activity) ||
        (typeof o.status === "string" && o.status) ||
        (typeof o.scan === "string" && o.scan) ||
        (typeof o.current_status === "string" && o.current_status) ||
        "";
      const label = labelRaw.trim();
      if (!label) continue;
      const at =
        (typeof o.at === "string" && o.at) ||
        (typeof o.date === "string" && o.date) ||
        (typeof o.current_timestamp === "string" && o.current_timestamp) ||
        undefined;
      const location =
        (typeof o.location === "string" && o.location) ||
        (typeof o.scan_location === "string" && o.scan_location) ||
        undefined;
      out.push({ label, at, location });
    }
    return out.sort((a, b) => {
      const ta = a.at ? Date.parse(a.at) : NaN;
      const tb = b.at ? Date.parse(b.at) : NaN;
      if (!Number.isNaN(ta) && !Number.isNaN(tb) && ta !== tb) return ta - tb;
      return 0;
    });
  } catch {
    return [];
  }
}

export function formatCourierStepTime(at?: string): string | null {
  if (!at?.trim()) return null;
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return at.trim();
  return d.toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" });
}

export function primaryShipmentForOrder(detail: AccountOrderDetailPayload | undefined) {
  const list = detail?.shipments ?? [];
  const withTracks = list.find((s) => (s.trackingEventsJson ?? "").trim().length > 0);
  return withTracks ?? list[0];
}

export function refundTrackingStateForOrder(
  statusName: string | undefined,
  detail: AccountOrderDetailPayload | undefined
): RefundTrackingState {
  const rs = detail?.refundSettlementStatus?.trim().toLowerCase();
  if (rs === "refund_failed") return "failed";
  if (rs === "refund_processed") return "processed";
  if (rs === "refund_pending") return "initiated";
  const status = (statusName ?? "").trim().toLowerCase();
  const events = detail?.events ?? [];
  const eventTypes = events.map((e) => (e.eventType ?? "").trim().toLowerCase());
  if (eventTypes.some((x) => x === "refund_failed")) return "failed";
  if (eventTypes.some((x) => x === "refund_recorded")) return "processed";
  if (eventTypes.some((x) => x === "refund_initiated")) return "initiated";
  if (status.includes("refund")) return "processed";
  if (status.includes("cancel")) return "initiated";
  return "none";
}

export function customerOrderStatusHeadline(
  statusName: string | undefined,
  detail: AccountOrderDetailPayload | undefined
): string {
  const base = (statusName ?? "").trim();
  const sn = base.toLowerCase();
  if (detail?.awaitingPayment) return "Awaiting payment";
  if (sn.includes("partially_cancelled")) return "Partially cancelled";
  if (sn.includes("cancel_pending")) return "Cancellation in progress · awaiting courier";
  // The refund, if there is one, has its own line on the card.
  if (sn.includes("cancelled") || sn.includes("canceled")) return "Cancelled";
  const plain = base.replace(/_/g, " ");
  return plain.charAt(0).toUpperCase() + plain.slice(1);
}

function thumbnailUrlFromProductImages(
  images:
    | Array<{
        url?: string | null;
        thumbnailUrl?: string | null;
        thumbnail_url?: string | null;
      }>
    | undefined
): string | null {
  if (!images?.length) return null;
  const list = images.filter((i) => i?.url || i?.thumbnailUrl || i?.thumbnail_url);
  const img0 = list[0];
  const raw = img0?.thumbnailUrl ?? img0?.thumbnail_url ?? img0?.url;
  const s = typeof raw === "string" ? raw.trim() : "";
  return s || null;
}

export function lineThumbnailUrl(line: AccountOrderDetailRow): string | null {
  return thumbnailUrlFromProductImages(line.productDetails?.[0]?.images);
}

export function isExternalProductImage(src: string | undefined): boolean {
  if (!src || src.startsWith("/") || src.startsWith("data:")) return false;
  try {
    const host = new URL(src).hostname;
    return host !== "images.unsplash.com";
  } catch {
    return false;
  }
}

export function sortOrdersLatestFirst(list: AccountOrderRow[]): AccountOrderRow[] {
  return [...list].sort((a, b) => {
    const tb = Date.parse(b.orderDate);
    const ta = Date.parse(a.orderDate);
    if (!Number.isNaN(ta) && !Number.isNaN(tb) && tb !== ta) return tb - ta;
    return Number(b.orderId) - Number(a.orderId);
  });
}

/** Hide cancel when status is clearly terminal or past fulfilment; server still enforces rules. */
function orderWithinCancelWindow(
  orderDateRaw: string,
  cancelWindowHours: number,
  cancelWindowEndsAt?: string | null
): boolean {
  const explicitDeadline = cancelWindowEndsAt ? Date.parse(cancelWindowEndsAt) : Number.NaN;
  const deadline = Number.isNaN(explicitDeadline)
    ? (() => {
        const createdAt = Date.parse(orderDateRaw);
        if (Number.isNaN(createdAt)) return Number.NaN;
        return createdAt + cancelWindowHours * 60 * 60 * 1000;
      })()
    : explicitDeadline;
  if (Number.isNaN(deadline)) return false;
  return Date.now() < deadline;
}

/** Hide cancel when status is clearly terminal or window has elapsed; server still enforces rules. */
export function orderMayBeCancelledByCustomer(
  statusName: string | undefined,
  orderDate: string,
  cancelWindowHours: number,
  cancelWindowEndsAt?: string | null
): boolean {
  const s = (statusName ?? "").toLowerCase();
  if (s.includes("cancel") && !s.includes("partially_cancelled")) return false;
  if (s.includes("deliver")) return false;
  if (s.includes("ship")) return false;
  if (s.includes("transit")) return false;
  if (s.includes("refund")) return false;
  return orderWithinCancelWindow(orderDate, cancelWindowHours, cancelWindowEndsAt);
}

export function normalizePaymentMethod(raw: string | null | undefined): string {
  return (raw ?? "prepaid").trim().toLowerCase();
}

export function latestDeliveredAtForOrder(detail: AccountOrderDetailPayload | undefined): number {
  const deliveredAtValues = (detail?.shipments ?? [])
    .map((s) => Date.parse(s.deliveredAt ?? ""))
    .filter((v) => Number.isFinite(v));
  if (deliveredAtValues.length) return Math.max(...deliveredAtValues);
  const status = (detail?.statusName ?? "").toLowerCase();
  const fulfillment = (detail?.fulfillmentState ?? "").toLowerCase();
  if (status.includes("deliver") || fulfillment.includes("deliver")) {
    const fallback = Date.parse(detail?.order?.orderDate ?? "");
    if (Number.isFinite(fallback)) return fallback;
  }
  return Number.NaN;
}

export function orderWithinReturnWindow(deliveredAtEpochMs: number, returnWindowDays: number): boolean {
  if (!Number.isFinite(deliveredAtEpochMs)) return false;
  const days = Number.isFinite(returnWindowDays) && returnWindowDays > 0 ? returnWindowDays : 7;
  const deadline = deliveredAtEpochMs + days * 24 * 60 * 60 * 1000;
  return Date.now() <= deadline;
}

export function returnStatusLabel(rawStatus: string): string {
  const s = rawStatus.trim().toLowerCase();
  if (s === "requested") return "Return requested";
  if (s === "approved" || s === "in_transit") return "Return in progress";
  if (s === "received") return "Received at store";
  if (s === "refund_pending") return "Refund processing";
  if (s === "refunded") return "Refunded";
  if (s === "rejected") return "Return rejected";
  if (s === "cancelled") return "Return cancelled";
  return "Return in progress";
}

export function lineReturnStatus(
  detail: AccountOrderDetailPayload | undefined,
  orderDetailId: string
): string | null {
  const statuses: string[] = [];
  for (const request of detail?.returnRequests ?? []) {
    for (const item of request.items ?? []) {
      if (item.orderDetailId === orderDetailId) {
        const status = (item.status || request.status || "").trim();
        if (status) statuses.push(status);
      }
    }
  }
  if (statuses.length === 0) return null;
  const priority = [
    "refunded",
    "refund_pending",
    "received",
    "in_transit",
    "approved",
    "requested",
    "rejected",
    "cancelled",
  ];
  for (const state of priority) {
    const found = statuses.find((s) => s.toLowerCase() === state);
    if (found) return found;
  }
  return statuses[0] ?? null;
}

export function lineHasActiveReturn(detail: AccountOrderDetailPayload | undefined, orderDetailId: string): boolean {
  const status = lineReturnStatus(detail, orderDetailId);
  if (!status) return false;
  const s = status.toLowerCase();
  return s !== "rejected" && s !== "cancelled";
}

export function exchangeStatusLabel(rawStatus: string, replacementOrderId?: string | null): string {
  const s = rawStatus.trim().toLowerCase();
  if (s === "requested") return "Exchange requested";
  if (s === "approved" || s === "in_transit") return "Exchange in progress";
  if (s === "received") return "Received at store. Preparing replacement";
  if (s === "completed") {
    return replacementOrderId ? `Exchange complete: replacement order #${replacementOrderId}` : "Exchange complete";
  }
  if (s === "rejected") return "Exchange rejected";
  if (s === "cancelled") return "Exchange cancelled";
  return "Exchange in progress";
}

export function lineExchangeRequest(
  detail: AccountOrderDetailPayload | undefined,
  orderDetailId: string
): AccountOrderDetailPayload["exchangeRequests"][number] | null {
  const requests = (detail?.exchangeRequests ?? []).filter((r) => r.orderDetailId === orderDetailId);
  if (requests.length === 0) return null;
  const priority = ["completed", "received", "in_transit", "approved", "requested", "rejected", "cancelled"];
  for (const state of priority) {
    const found = requests.find((r) => r.status.toLowerCase() === state);
    if (found) return found;
  }
  return requests[0] ?? null;
}

export function lineHasActiveExchange(detail: AccountOrderDetailPayload | undefined, orderDetailId: string): boolean {
  const request = lineExchangeRequest(detail, orderDetailId);
  if (!request) return false;
  const s = request.status.toLowerCase();
  return s !== "rejected" && s !== "cancelled";
}
