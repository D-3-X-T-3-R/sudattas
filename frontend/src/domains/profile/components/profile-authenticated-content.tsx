/* eslint-disable max-lines, max-lines-per-function */
"use client";

import { PhoneNumberInput } from "@/components/phone-number-input";
import { AddressLocationFields } from "@/components/address-location-fields";
import { RowsSkeleton } from "@/components/ui/skeleton";
import Image from "next/image";
import Link from "next/link";
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ComponentType,
  type Dispatch,
  type ReactNode,
  type SetStateAction,
  type SVGProps,
} from "react";
import type { AddressFormState, ProfileFormState } from "@/domains/profile/types";
import { formatInrFromPaise, formatInrDisplay } from "@/lib/money";
import { Check, MapPin, X } from "lucide-react";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { Kicker, HeroHeading } from "@/components/ui/typography";
import { cn } from "@/lib/utils";

export type ShippingAddressRow = {
  shippingAddressId: string;
  userId?: string | null;
  isDefault?: boolean;
  recipientName?: string | null;
  phoneNumber?: string | null;
  country: string;
  stateRegion: string;
  city: string;
  postalCode: string;
  road?: string | null;
  apartmentNoOrName?: string | null;
};

export type AccountOrderRow = {
  orderId: string;
  userId: string;
  orderDate: string;
  cancelWindowEndsAt?: string | null;
  paymentMethod?: string | null;
  totalAmountPaise: string;
  totalAmountFormatted: string;
  statusId: string;
  statusName: string;
  invoiceId?: string | null;
  invoiceNumber?: string | null;
  invoiceGeneratedAt?: string | null;
  invoiceAvailable?: boolean | null;
  invoiceUrl?: string | null;
  cancelWindowHours?: number;
  returnWindowDays?: number;
};

export type AccountProfileRow = {
  userId: string;
  email: string;
  fullName?: string | null;
  address?: string | null;
  phone?: string | null;
  createDate: string;
  firstName?: string | null;
  lastName?: string | null;
  gender?: string | null;
  dateOfBirth?: string | null;
};

export type AccountOrderDetailRow = {
  orderDetailId: string;
  variantId: string;
  quantity: string;
  pricePaise: string;
  lineTotalMinor?: string;
  itemStatus?: string;
  cancelledAt?: string | null;
  priceFormatted: string;
  productDetails?: Array<{
    productId?: string;
    name?: string;
    formatted?: string;
    images?: Array<{
      url?: string | null;
      thumbnailUrl?: string | null;
      thumbnail_url?: string | null;
    }>;
    categoryDetails?: Array<{ categoryId?: string; name?: string; exchangeEligible?: boolean }>;
    /** Sibling sizes of this same product — the pool a customer can request an exchange into. */
    variantStock?: Array<{ variantId?: string; sizeId?: string; sizeName?: string; quantity?: number }>;
  }>;
};

export type AccountOrderDetailPayload = {
  order: AccountOrderRow & {
    orderDetails?: AccountOrderDetailRow[];
  };
  statusName: string;
  /** From Orders.refund_settlement_status (GraphQL). */
  refundSettlementStatus?: string | null;
  paymentIntents: Array<{
    intentId: string;
    amountPaise: string;
    currency?: string | null;
    status: string;
    razorpayPaymentId?: string | null;
    createdAt: string;
  }>;
  shipments: Array<{
    shipmentId: string;
    status: string;
    carrier?: string | null;
    awbCode?: string | null;
    createdAt: string;
    deliveredAt?: string | null;
    trackingEventsJson?: string | null;
    shiprocketStatusId?: string | null;
    shiprocketStatusLabel?: string | null;
  }>;
  events: Array<{
    eventId: string;
    eventType: string;
    fromStatus: string;
    toStatus: string;
    actorType: string;
    message: string;
    createdAt: string;
  }>;
  fulfillmentState: string;
  paymentState: string;
  returnWindowDays: number;
  exchangeRequests: Array<{
    exchangeId: string;
    orderId: string;
    userId: string;
    orderDetailId: string;
    desiredVariantId: string;
    quantity: string;
    status: string;
    reason: string;
    createdAt: string;
    receivedAt?: string | null;
    replacementOrderId?: string | null;
  }>;
  returnRequests: Array<{
    returnId: string;
    orderId: string;
    userId: string;
    status: string;
    reason: string;
    createdAt: string;
    receivedAt?: string | null;
    refundAttemptId?: string | null;
    items: Array<{
      returnId: string;
      orderDetailId: string;
      quantity: string;
      refundAmountMinor: string;
      status: string;
    }>;
  }>;
  refundSummary?: {
    itemRefundMinor: number;
    shippingRefundMinor: number;
    totalRefundMinor: number;
    totalRefundFormatted: string;
    itemRefundFormatted: string;
    shippingRefundFormatted: string;
  };
};

// Temporarily disabled (2026-09-12) to test the new exchange flow in isolation, without
// returns competing for the same order line — flip back to true to re-enable. Backend
// mutations/queries are untouched by this flag; see mutation_root.rs/query_root.rs for the
// matching GraphQL-side disable.
const RETURNS_ENABLED = false;

type ProfileNavId = "profile" | "orders" | "addresses" | "settings" | "support";
type SupportCategory = "order" | "payment" | "refund" | "shipping" | "account";

function formatAddress(a: ShippingAddressRow): string {
  const parts = [
    a.recipientName,
    a.phoneNumber,
    [a.apartmentNoOrName, a.road].filter(Boolean).join(", "),
    a.city,
    a.stateRegion,
    a.postalCode,
    a.country,
  ].filter((v) => v && String(v).trim());
  return parts.join(", ");
}

/** Address line only, without name/phone which are rendered separately in the address card. */
function formatAddressBody(a: ShippingAddressRow): string {
  const parts = [
    [a.apartmentNoOrName, a.road].filter(Boolean).join(", "),
    a.city,
    a.stateRegion,
    a.postalCode,
    a.country,
  ].filter((v) => v && String(v).trim());
  return parts.join(", ");
}

function formatOrderDateShort(raw: string): string {
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString("en-IN", { day: "2-digit", month: "short", year: "numeric" });
}

type TrackingStepState = "done" | "current" | "pending";
type RefundTrackingState = "none" | "initiated" | "processed" | "failed";

function fulfillmentTrackingSteps(fulfillmentState: string | undefined): { label: string; step: TrackingStepState }[] {
  const f = (fulfillmentState ?? "").toLowerCase();
  const delivered = f.includes("delivered");
  const shipped = delivered || f.includes("transit") || f.includes("shipped") || f.includes("in_transit");
  return [
    { label: "Placed", step: "done" },
    { label: "Shipped", step: delivered ? "done" : shipped ? "current" : "pending" },
    { label: "Delivered", step: delivered ? "done" : "pending" },
  ];
}

export type CourierTrackingStep = { label: string; at?: string; location?: string };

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

function formatCourierStepTime(at?: string): string | null {
  if (!at?.trim()) return null;
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return at.trim();
  return d.toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" });
}

function primaryShipmentForOrder(detail: AccountOrderDetailPayload | undefined) {
  const list = detail?.shipments ?? [];
  const withTracks = list.find((s) => (s.trackingEventsJson ?? "").trim().length > 0);
  return withTracks ?? list[0];
}

function refundTrackingStateForOrder(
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

function customerOrderStatusHeadline(
  statusName: string | undefined,
  detail: AccountOrderDetailPayload | undefined
): string {
  const base = (statusName ?? "").trim();
  const sn = base.toLowerCase();
  if (sn.includes("partially_cancelled")) return "Partially cancelled";
  if (sn.includes("cancel_pending")) return "Cancellation in progress · awaiting courier";
  const paid =
    (detail?.paymentState ?? "").toLowerCase().includes("paid");
  const refundState = refundTrackingStateForOrder(statusName, detail);
  if ((sn.includes("cancelled") || sn.includes("canceled")) && paid) {
    if (refundState === "failed") return "Cancelled · refund failed";
    if (refundState === "initiated") return "Cancelled · refund processing";
    if (refundState === "processed" || sn.includes("refund")) return "Cancelled · refunded";
    return "Cancelled · settlement updating";
  }
  return base || statusName?.trim() || "";
}

function OrderTrackingPanel({ fulfillmentState }: { fulfillmentState: string | undefined }) {
  const steps = fulfillmentTrackingSteps(fulfillmentState);
  return (
    <div className="shrink-0 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-4 py-4 shadow-[var(--shadow-subtle)] lg:min-w-[140px]">
      <Kicker tone="accent">Tracking</Kicker>
      <ul className="mt-4 space-y-0">
        {steps.map((s, i) => {
          const dot =
            s.step === "done"
              ? "bg-[var(--color-green)]"
              : s.step === "current"
                ? "bg-[var(--color-gold)]"
                : "bg-[var(--color-line-strong)]";
          const textMuted = s.step === "pending" ? "text-[var(--color-muted)]" : "text-[var(--color-ink)]";
          return (
            <li key={s.label} className="flex gap-3">
              <div className="flex flex-col items-center pt-0.5">
                <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${dot}`} aria-hidden />
                {i < steps.length - 1 ? <span className="my-0.5 min-h-[14px] w-px flex-1 bg-[var(--color-line)]" aria-hidden /> : null}
              </div>
              <span className={`pb-3 text-sm font-medium leading-tight ${textMuted}`}>{s.label}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function FulfillmentTrackingPanel({
  fulfillmentState,
  trackingEventsJson,
  awbCode,
}: {
  fulfillmentState: string | undefined;
  trackingEventsJson?: string | null;
  awbCode?: string | null;
}) {
  const courierSteps = useMemo(() => parseShipmentTrackingJson(trackingEventsJson), [trackingEventsJson]);

  if (courierSteps.length > 0) {
    const delivered = courierSteps.some((x) => x.label.toLowerCase().includes("deliver"));
    return (
      <div className="shrink-0 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-4 py-4 shadow-[var(--shadow-subtle)] lg:min-w-[180px] lg:max-w-[220px]">
        <Kicker tone="accent">Delivery updates</Kicker>
        {awbCode?.trim() ? (
          <p className="mt-1.5 font-mono text-[11px] text-[var(--color-muted)]">AWB {awbCode.trim()}</p>
        ) : null}
        <ul className="mt-3 space-y-0" aria-label="Courier tracking timeline">
          {courierSteps.map((s, i) => {
            const isLast = i === courierSteps.length - 1;
            const step: TrackingStepState = delivered ? "done" : isLast ? "current" : "done";
            const dot =
              step === "done" ? "bg-[var(--color-green)]" : step === "current" ? "bg-[var(--color-gold)]" : "bg-[var(--color-line-strong)]";
            const textMuted = "text-[var(--color-ink)]";
            const sub = [formatCourierStepTime(s.at), s.location?.trim()].filter(Boolean).join(" Â· ");
            return (
              <li key={`${i}-${s.label}`} className="flex gap-3">
                <div className="flex flex-col items-center pt-0.5">
                  <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${dot}`} aria-hidden />
                  {i < courierSteps.length - 1 ? (
                    <span className="my-0.5 min-h-[14px] w-px flex-1 bg-[var(--color-line)]" aria-hidden />
                  ) : null}
                </div>
                <div className={`min-w-0 pb-3 ${textMuted}`}>
                  <span className="block text-sm font-medium leading-tight">{s.label}</span>
                  {sub ? <span className="mt-0.5 block text-xs text-[var(--color-muted)]">{sub}</span> : null}
                </div>
              </li>
            );
          })}
        </ul>
      </div>
    );
  }

  return <OrderTrackingPanel fulfillmentState={fulfillmentState} />;
}

function RefundTrackingPanel({ state }: { state: RefundTrackingState }) {
  const label =
    state === "processed"
      ? "Refund completed"
      : state === "failed"
        ? "Refund failed"
        : "Refund in progress";
  const detail =
    state === "processed"
      ? "Money has been refunded to the original payment method."
      : state === "failed"
        ? "Refund failed at payment gateway. Please contact support."
        : "Refund has been requested and is being processed by Razorpay.";
  return (
    <div className="shrink-0 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] px-4 py-4 shadow-[var(--shadow-subtle)] lg:min-w-[180px] lg:max-w-[240px]">
      <Kicker tone="accent">Track refund</Kicker>
      <p className="mt-2 text-sm font-semibold text-[var(--color-ink)]">{label}</p>
      <p className="mt-1 text-xs leading-relaxed text-[var(--color-muted)]">{detail}</p>
    </div>
  );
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

/** Prefer thumbnail URL for list rows; matches cart/storefront image resolution. */
function firstOrderLineThumbnailUrl(detail: AccountOrderDetailPayload | undefined): string | null {
  const lines = detail?.order?.orderDetails;
  if (!lines?.length) return null;
  return thumbnailUrlFromProductImages(lines[0].productDetails?.[0]?.images);
}

function lineThumbnailUrl(line: AccountOrderDetailRow): string | null {
  return thumbnailUrlFromProductImages(line.productDetails?.[0]?.images);
}

function isExternalProductImage(src: string | undefined): boolean {
  if (!src || src.startsWith("/") || src.startsWith("data:")) return false;
  try {
    const host = new URL(src).hostname;
    return host !== "images.unsplash.com";
  } catch {
    return false;
  }
}

/** Line-item row label: single line keeps short copy; multi-line orders show position (Option A). */
function orderLabelForLineItem(orderId: string, lineIndex: number, lineTotal: number): string {
  if (lineTotal > 1) {
    return `Order #${orderId} \u2022 Item ${lineIndex} of ${lineTotal}`;
  }
  return `Order #${orderId}`;
}

function singleOrderLineItemPresentation(
  order: AccountOrderRow,
  line: AccountOrderDetailRow,
  lineIndex: number,
  lineTotal: number
) {
  const dateStr = formatOrderDateShort(order.orderDate);
  const name = line.productDetails?.[0]?.name?.trim() || "Item";
  const formatted = formatInrDisplay(line.productDetails?.[0]?.formatted?.trim() ?? "");
  const qty = Number(line.quantity) || 1;
  const bits = [formatted, `Qty ${qty}`, `Ordered on ${dateStr}`].filter(Boolean);
  const price = formatInrFromPaise(line.pricePaise);
  return {
    title: name,
    orderLabel: orderLabelForLineItem(order.orderId, lineIndex, lineTotal),
    detailLine: bits.join(" \u2022 "),
    price,
  };
}

/** Aggregate row while order lines are not loaded yet (or empty). */
function orderLinePresentation(order: AccountOrderRow, detail: AccountOrderDetailPayload | undefined) {
  const totalStr = formatInrFromPaise(order.totalAmountPaise);
  const dateStr = formatOrderDateShort(order.orderDate);
  const lines = detail?.order?.orderDetails;
  if (!lines?.length) {
    return {
      title: "Order items",
      orderLabel: `Order #${order.orderId}`,
      detailLine: `Ordered on ${dateStr}`,
      price: totalStr,
    };
  }
  const first = lines[0];
  const name = first.productDetails?.[0]?.name?.trim() || "Item";
  const title = lines.length > 1 ? `${name} + ${lines.length - 1} more` : name;
  const qtyTotal = lines.reduce((sum, row) => sum + (Number(row.quantity) || 0), 0) || Number(first.quantity) || 1;
  const formatted = formatInrDisplay(first.productDetails?.[0]?.formatted?.trim() ?? "");
  const bits = [formatted, `Qty ${qtyTotal}`, `Ordered on ${dateStr}`].filter(Boolean);
  const price = lines.length === 1 ? formatInrFromPaise(first.pricePaise) : totalStr;
  return {
    title,
    orderLabel: `Order #${order.orderId}`,
    detailLine: bits.join(" \u2022 "),
    price,
  };
}

function sortOrdersLatestFirst(list: AccountOrderRow[]): AccountOrderRow[] {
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
function orderMayBeCancelledByCustomer(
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

function normalizePaymentMethod(raw: string | null | undefined): string {
  return (raw ?? "prepaid").trim().toLowerCase();
}

function latestDeliveredAtForOrder(detail: AccountOrderDetailPayload | undefined): number {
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

function orderWithinReturnWindow(deliveredAtEpochMs: number, returnWindowDays: number): boolean {
  if (!Number.isFinite(deliveredAtEpochMs)) return false;
  const days = Number.isFinite(returnWindowDays) && returnWindowDays > 0 ? returnWindowDays : 7;
  const deadline = deliveredAtEpochMs + days * 24 * 60 * 60 * 1000;
  return Date.now() <= deadline;
}

function returnStatusLabel(rawStatus: string): string {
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

function lineReturnStatus(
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

function lineHasActiveReturn(detail: AccountOrderDetailPayload | undefined, orderDetailId: string): boolean {
  const status = lineReturnStatus(detail, orderDetailId);
  if (!status) return false;
  const s = status.toLowerCase();
  return s !== "rejected" && s !== "cancelled";
}

function exchangeStatusLabel(rawStatus: string, replacementOrderId?: string | null): string {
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

function lineExchangeRequest(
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

function lineHasActiveExchange(detail: AccountOrderDetailPayload | undefined, orderDetailId: string): boolean {
  const request = lineExchangeRequest(detail, orderDetailId);
  if (!request) return false;
  const s = request.status.toLowerCase();
  return s !== "rejected" && s !== "cancelled";
}

function UserIcon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
      <path d="M20 21a8 8 0 0 0-16 0" />
      <circle cx="12" cy="8" r="4" />
    </svg>
  );
}

function BoxIcon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
      <path d="M12 3 4.5 7.2 12 11.5l7.5-4.3L12 3Z" />
      <path d="M4.5 7.2V16.8L12 21l7.5-4.2V7.2" />
      <path d="M12 11.5V21" />
    </svg>
  );
}

function LocationIcon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
      <path d="M12 21s7-4.35 7-11a7 7 0 1 0-14 0c0 6.65 7 11 7 11Z" />
      <circle cx="12" cy="10" r="2.5" />
    </svg>
  );
}

function ShieldIcon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
      <path d="M12 3l7 3v6c0 5-3.5 8-7 9-3.5-1-7-4-7-9V6l7-3Z" />
      <path d="m9.5 12 1.7 1.7 3.8-3.8" />
    </svg>
  );
}

function HeadsetIcon(props: SVGProps<SVGSVGElement>) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
      <path d="M4 13a8 8 0 0 1 16 0" />
      <rect x="3" y="12" width="4" height="7" rx="2" />
      <rect x="17" y="12" width="4" height="7" rx="2" />
    </svg>
  );
}

type SidebarIconComponent = ComponentType<SVGProps<SVGSVGElement>>;

function ProfileSidebarItem({
  id,
  icon: Icon,
  label,
  active,
  onClick,
}: {
  id: ProfileNavId;
  icon: SidebarIconComponent;
  label: string;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      data-tab-id={id}
      aria-current={active ? "page" : undefined}
      className={`profile-mobile-tab relative flex aspect-square w-14 items-center justify-center justify-self-center rounded-full border border-transparent p-0 text-center transition duration-300 lg:aspect-auto lg:w-full lg:justify-start lg:gap-3 lg:rounded-md lg:border-y-0 lg:border-r-0 lg:border-l-2 lg:px-4 lg:py-3 lg:text-left ${
        active
          ? "text-white lg:text-[var(--color-green)]"
          : "text-[var(--color-green)] lg:text-[var(--color-ink)] lg:hover:bg-[var(--color-surface-soft)] lg:hover:text-[var(--color-green)]"
      }`}
    >
      <span
        className={`flex h-14 w-14 shrink-0 items-center justify-center rounded-full transition lg:h-9 lg:w-9 ${
          active
            ? "border-0 bg-transparent text-white shadow-none lg:text-[var(--color-gold)]"
            : "border border-[var(--color-green)]/10 bg-white/55 text-[var(--color-green)] lg:border-0 lg:bg-transparent lg:text-[var(--color-muted)]"
        }`}
      >
        <Icon className="h-6 w-6 lg:h-5 lg:w-5" />
      </span>
      <span className="sr-only text-[12px] font-semibold uppercase leading-5 tracking-[0.2em] lg:not-sr-only">{label}</span>
    </button>
  );
}

function AccountCard({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div
      className={cn(
        "rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)] lg:p-8",
        className
      )}
    >
      {children}
    </div>
  );
}

type ProfileAuthenticatedContentProps = {
  displayName: string;
  displayEmail: string;
  profileImage?: string | null;
  loginMethodLabel: string;
  /** Same data already loaded to populate this page — reused for the "Download my data" export, not a fresh fetch. */
  accountProfile: AccountProfileRow | null;
  error: string | null;
  loadingData: boolean;
  addresses: ShippingAddressRow[];
  orders: AccountOrderRow[];
  orderDetailsById: Record<string, AccountOrderDetailPayload>;
  form: AddressFormState;
  setForm: Dispatch<SetStateAction<AddressFormState>>;
  canSaveAddress: boolean;
  adding: boolean;
  addAddress: () => Promise<boolean | undefined>;
  updateAddress: (shippingAddressId: string) => Promise<boolean | undefined>;
  deleteAddress: (shippingAddressId: string) => Promise<void>;
  setDefaultAddress: (shippingAddressId: string) => Promise<void>;
  profileForm: ProfileFormState;
  setProfileForm: Dispatch<SetStateAction<ProfileFormState>>;
  canSaveProfile: boolean;
  savingProfile: boolean;
  updateProfile: () => Promise<void>;
  ensureOrderDetailLoaded: (orderId: string) => Promise<void>;
  refreshOrderDetail: (orderId: string) => Promise<void>;
  cancelOrder: (orderId: string) => Promise<void>;
  cancelOrderItems: (orderId: string, orderDetailIds: string[]) => Promise<void>;
  requestReturn: (orderId: string, orderDetailIds: string[], reason: string) => Promise<void>;
  requestExchange: (
    orderId: string,
    orderDetailId: string,
    desiredVariantId: string,
    reason: string
  ) => Promise<void>;
  onSignOut: () => void;
};

export function ProfileAuthenticatedContent({
  displayName,
  displayEmail,
  profileImage,
  loginMethodLabel,
  accountProfile,
  error,
  loadingData,
  addresses,
  orders,
  orderDetailsById,
  form,
  setForm,
  canSaveAddress,
  adding,
  addAddress,
  updateAddress,
  deleteAddress,
  setDefaultAddress,
  profileForm,
  setProfileForm,
  canSaveProfile,
  savingProfile,
  updateProfile,
  ensureOrderDetailLoaded,
  refreshOrderDetail,
  cancelOrder,
  cancelOrderItems,
  requestReturn,
  requestExchange,
  onSignOut,
}: ProfileAuthenticatedContentProps) {
  const [activeNav, setActiveNav] = useState<ProfileNavId>("profile");
  const [cancellingOrderId, setCancellingOrderId] = useState<string | null>(null);
  const [cancellingItemKey, setCancellingItemKey] = useState<string | null>(null);
  const [cancelDialogOrderId, setCancelDialogOrderId] = useState<string | null>(null);
  const [cancelDialogItem, setCancelDialogItem] = useState<{ orderId: string; orderDetailId: string } | null>(null);
  const [returnSelectionByOrder, setReturnSelectionByOrder] = useState<Record<string, string[]>>({});
  const [returnReasonByOrder, setReturnReasonByOrder] = useState<Record<string, string>>({});
  const [requestingReturnOrderId, setRequestingReturnOrderId] = useState<string | null>(null);
  const [exchangeDialogContext, setExchangeDialogContext] = useState<{
    lineKey: string;
    orderId: string;
    orderDetailId: string;
    productName: string;
    currentSizeName: string;
    sizeOptions: Array<{ variantId?: string; sizeName?: string; quantity?: number }>;
  } | null>(null);
  const [exchangeDraftByLine, setExchangeDraftByLine] = useState<
    Record<string, { desiredVariantId: string; reason: string }>
  >({});
  const [requestingExchangeLine, setRequestingExchangeLine] = useState<string | null>(null);
  const [refreshingOrderId, setRefreshingOrderId] = useState<string | null>(null);
  const [addressDialogOpen, setAddressDialogOpen] = useState(false);
  const [editingAddressId, setEditingAddressId] = useState<string | null>(null);
  const [supportCategory, setSupportCategory] = useState<SupportCategory>("order");
  const [supportOrderId, setSupportOrderId] = useState<string>("");
  const [supportMessage, setSupportMessage] = useState<string>("");
  const [supportFiles, setSupportFiles] = useState<File[]>([]);
  const [supportError, setSupportError] = useState("");

  useEffect(() => {
    if (activeNav !== "orders" || orders.length === 0) return;
    let cancelled = false;
    const queue = sortOrdersLatestFirst(orders).map((o) => o.orderId);
    const ORDER_DETAIL_FETCH_CONCURRENCY = 4;
    let next = 0;
    async function worker() {
      while (!cancelled && next < queue.length) {
        const orderId = queue[next++];
        await ensureOrderDetailLoaded(orderId);
      }
    }
    void Promise.all(
      Array.from({ length: Math.min(ORDER_DETAIL_FETCH_CONCURRENCY, queue.length) }, worker)
    );
    return () => {
      cancelled = true;
    };
  }, [activeNav, orders, ensureOrderDetailLoaded]);

  const sortedOrders = useMemo(() => sortOrdersLatestFirst(orders), [orders]);

  const orderListEntries = useMemo(() => {
    const out: Array<{
      key: string;
      order: AccountOrderRow;
      detail: AccountOrderDetailPayload | undefined;
      line: AccountOrderDetailRow | undefined;
      lineIndex: number;
      lineTotal: number;
    }> = [];
    for (const o of sortedOrders) {
      const detail = orderDetailsById[o.orderId];
      const lines = detail?.order?.orderDetails;
      if (lines && lines.length > 0) {
        const lineTotal = lines.length;
        lines.forEach((line, idx) => {
          out.push({
            key: `${o.orderId}-${line.orderDetailId}`,
            order: o,
            detail,
            line,
            lineIndex: idx + 1,
            lineTotal,
          });
        });
      } else {
        out.push({
          key: `${o.orderId}-pending`,
          order: o,
          detail,
          line: undefined,
          lineIndex: 0,
          lineTotal: 0,
        });
      }
    }
    return out;
  }, [sortedOrders, orderDetailsById]);

  const confirmCancelOrder = async () => {
    if (cancelDialogItem) {
      const { orderId, orderDetailId } = cancelDialogItem;
      const key = `${orderId}:${orderDetailId}`;
      setCancelDialogItem(null);
      setCancellingItemKey(key);
      try {
        await cancelOrderItems(orderId, [orderDetailId]);
      } finally {
        setCancellingItemKey(null);
      }
      return;
    }
    const id = cancelDialogOrderId;
    if (!id) return;
    setCancelDialogOrderId(null);
    setCancellingOrderId(id);
    try {
      await cancelOrder(id);
    } finally {
      setCancellingOrderId(null);
    }
  };

  const toggleReturnSelection = (orderId: string, orderDetailId: string) => {
    setReturnSelectionByOrder((prev) => {
      const next = { ...prev };
      const current = new Set(next[orderId] ?? []);
      if (current.has(orderDetailId)) current.delete(orderDetailId);
      else current.add(orderDetailId);
      next[orderId] = Array.from(current);
      return next;
    });
  };

  const submitReturnRequest = async (orderId: string) => {
    const selected = returnSelectionByOrder[orderId] ?? [];
    const reason = (returnReasonByOrder[orderId] ?? "").trim();
    if (!selected.length || !reason) return;
    setRequestingReturnOrderId(orderId);
    try {
      await requestReturn(orderId, selected, reason);
      setReturnSelectionByOrder((prev) => ({ ...prev, [orderId]: [] }));
      setReturnReasonByOrder((prev) => ({ ...prev, [orderId]: "" }));
    } finally {
      setRequestingReturnOrderId((prev) => (prev === orderId ? null : prev));
    }
  };

  const submitExchangeRequest = async (orderId: string, orderDetailId: string, lineKey: string) => {
    const draft = exchangeDraftByLine[lineKey];
    const desiredVariantId = (draft?.desiredVariantId ?? "").trim();
    const reason = (draft?.reason ?? "").trim();
    if (!desiredVariantId || !reason) return;
    setRequestingExchangeLine(lineKey);
    try {
      await requestExchange(orderId, orderDetailId, desiredVariantId, reason);
      setExchangeDraftByLine((prev) => ({ ...prev, [lineKey]: { desiredVariantId: "", reason: "" } }));
      setExchangeDialogContext((prev) => (prev?.lineKey === lineKey ? null : prev));
    } finally {
      setRequestingExchangeLine((prev) => (prev === lineKey ? null : prev));
    }
  };

  const defaultAddress = addresses.find((a) => a.isDefault) ?? addresses[0];

  const supportIssues = useMemo(() => {
    return sortedOrders
      .map((o) => {
        const detail = orderDetailsById[o.orderId];
        const refundState = refundTrackingStateForOrder(o.statusName, detail);
        const statusName = (o.statusName ?? "").toLowerCase();
        let issueType: string | null = null;
        let issueState = "Open";
        if (refundState === "failed") {
          issueType = "Refund";
          issueState = "Needs action";
        } else if (refundState === "initiated") {
          issueType = "Refund";
          issueState = "In progress";
        } else if ((detail?.fulfillmentState ?? "").toLowerCase().includes("issue")) {
          issueType = "Shipping";
          issueState = "In progress";
        } else if (statusName.includes("cancel")) {
          issueType = "Order";
          issueState = refundState === "processed" ? "Resolved" : "In progress";
        }
        if (!issueType) return null;
        return {
          orderId: o.orderId,
          type: issueType,
          state: issueState,
          at: formatOrderDateShort(o.orderDate),
        };
      })
      .filter((v): v is { orderId: string; type: string; state: string; at: string } => Boolean(v))
      .slice(0, 5);
  }, [sortedOrders, orderDetailsById]);

  const supportPaymentSummary = useMemo(() => {
    let pending = 0;
    let paid = 0;
    let refunded = 0;
    let failed = 0;
    for (const o of sortedOrders) {
      const p = (orderDetailsById[o.orderId]?.paymentState ?? "unknown").toLowerCase();
      if (p.includes("refund")) refunded += 1;
      else if (p.includes("paid") || p.includes("captured")) paid += 1;
      else if (p.includes("fail")) failed += 1;
      else pending += 1;
    }
    return { pending, paid, refunded, failed };
  }, [sortedOrders, orderDetailsById]);

  const supportLatestShipment = useMemo(() => {
    for (const o of sortedOrders) {
      const ship = primaryShipmentForOrder(orderDetailsById[o.orderId]);
      if (ship) return { orderId: o.orderId, ship };
    }
    return null;
  }, [sortedOrders, orderDetailsById]);

  const supportEmailHref = useMemo(() => {
    const subjectOrder = supportOrderId.trim() ? `Order #${supportOrderId.trim()} - ` : "";
    const subject = `${subjectOrder}${supportCategory} support request`;
    const lines = [
      `Customer: ${displayName}`,
      `Email: ${displayEmail}`,
      `Category: ${supportCategory}`,
      supportOrderId.trim() ? `Order ID: ${supportOrderId.trim()}` : "",
      "",
      supportMessage.trim() || "(Please describe your issue)",
      "",
      supportFiles.length > 0
        ? `Attachments selected in portal: ${supportFiles.map((f) => f.name).join(", ")}`
        : "",
    ].filter(Boolean);
    return `mailto:sudattasdesignerboutique@gmail.com?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(lines.join("\n"))}`;
  }, [displayEmail, displayName, supportCategory, supportFiles, supportMessage, supportOrderId]);

  const handleDownloadMyData = useCallback(() => {
    if (!accountProfile) return;
    const blob = new Blob([JSON.stringify(accountProfile, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `sudattas-my-data-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }, [accountProfile]);

  const navItems: { id: ProfileNavId; label: string; Icon: SidebarIconComponent }[] = [
    { id: "profile", label: "Profile", Icon: UserIcon },
    { id: "orders", label: "Orders", Icon: BoxIcon },
    { id: "addresses", label: "Addresses", Icon: LocationIcon },
    { id: "settings", label: "Account Settings", Icon: ShieldIcon },
    { id: "support", label: "Support", Icon: HeadsetIcon },
  ];
  const activeNavLabel = activeNav === "profile"
    ? "Edit profile"
    : navItems.find((item) => item.id === activeNav)?.label;

  const mainShell = (
    <div className="profile-account-shell mx-auto w-full max-w-[1440px] px-[var(--gutter-mobile)] pb-16 pt-4 lg:px-[var(--gutter-tablet)] lg:pt-6">
      <div className="profile-account-grid grid gap-4 lg:grid-cols-[260px_minmax(0,1fr)] lg:items-start lg:gap-8">
        <aside className="profile-account-header lg:sticky lg:top-[calc(var(--site-header-h)+1rem)]">
          <div className="flex flex-col items-center justify-center rounded-2xl px-4 pb-2 pt-1 text-center lg:min-h-[196px] lg:items-start lg:rounded-lg lg:bg-[var(--color-green)] lg:p-6 lg:text-left">
            <Kicker tone="inverse" className="hidden lg:block">Sudatta&apos;s</Kicker>
            <div className="flex w-full max-w-sm flex-row items-center justify-center gap-4 lg:mt-6 lg:max-w-none lg:justify-start">
              <div className="relative flex h-24 w-24 shrink-0 items-center justify-center overflow-hidden rounded-full border-2 border-[var(--color-gold)] bg-[var(--color-surface)] text-[var(--color-green)] shadow-[0_0_0_5px_rgba(var(--color-gold-rgb),0.12)] lg:h-16 lg:w-16 lg:border lg:border-[var(--color-gold)]/30 lg:bg-white/5 lg:text-[var(--color-gold-soft)] lg:shadow-[0_0_0_4px_rgba(var(--color-gold-rgb),0.08)]">
                {profileImage ? (
                  <Image
                    src={profileImage}
                    alt={`${displayName}'s profile photo`}
                    fill
                    sizes="(width < 64rem) 96px, 64px"
                    className="object-cover"
                  />
                ) : (
                  <UserIcon className="h-9 w-9 lg:h-7 lg:w-7" />
                )}
              </div>
              <div className="min-w-0 text-left">
                <p className="font-display text-xl font-semibold leading-tight text-[var(--color-ink)] lg:text-[2rem] lg:font-normal lg:leading-none lg:text-white">{displayName}</p>
                <p className="mt-1.5 max-w-[16rem] truncate rounded-full bg-[var(--color-green)] px-3 py-1 text-[10px] font-medium text-white lg:hidden">
                  {displayEmail}
                </p>
              </div>
            </div>
          </div>

          <div className="lg:contents">
            <nav className="account-mobile-tabs relative mx-auto mt-4 grid max-w-sm grid-cols-5 gap-3 lg:mt-6 lg:flex lg:max-w-none lg:flex-col lg:gap-4" aria-label="Account sections">
              <SlidingTabIndicator
                activeId={activeNav}
                className="rounded-full border-2 border-[var(--color-gold)] bg-[var(--color-green)] shadow-[0_8px_18px_rgba(24,74,57,0.18)] lg:rounded-md lg:border-y-0 lg:border-r-0 lg:bg-[var(--color-surface-soft)] lg:shadow-none"
              />
              {navItems.map((item) => (
                <ProfileSidebarItem
                  key={item.id}
                  id={item.id}
                  icon={item.Icon}
                  label={item.label}
                  active={activeNav === item.id}
                  onClick={() => setActiveNav(item.id)}
                />
              ))}
            </nav>

          </div>

          <Button type="button" variant="outline" onClick={onSignOut} className="mt-6 hidden w-full lg:inline-flex">
            Sign out
          </Button>
        </aside>

        <div key={activeNav} className="profile-mobile-content min-w-0" data-addresses={activeNav === "addresses"}>
          <p className="pb-3 text-sm font-semibold text-[var(--color-ink)] lg:hidden">{activeNavLabel}</p>
          {activeNav === "orders" ? (
            <div className="flex flex-col gap-6">
              <section className="bg-deep-feature hidden min-h-[196px] flex-col justify-center rounded-lg p-7 lg:flex">
                <HeroHeading inverse size="sm">Recent Orders</HeroHeading>
              </section>
              <div role="region" aria-label="Order list">
                {loadingData ? (
                  <RowsSkeleton label="Loading orders" />
                ) : orders.length === 0 ? (
                  <p className="text-sm text-[var(--color-muted)]">No orders yet.</p>
                ) : (
                  <div className="space-y-5 pb-2">
                    {orderListEntries.map((entry, index) => {
                      const { key, order: o, detail, line, lineIndex, lineTotal } = entry;
                      const cancelWindowHours = Math.max(1, Number(o.cancelWindowHours ?? 12));
                      const pres = line
                        ? singleOrderLineItemPresentation(o, line, lineIndex, lineTotal)
                        : orderLinePresentation(o, detail);
                      const thumbUrl = line ? lineThumbnailUrl(line) : firstOrderLineThumbnailUrl(detail);
                      const isFirstForOrder =
                        orderListEntries.findIndex((e) => e.order.orderId === o.orderId) === index;
                      const orderCanCancel = orderMayBeCancelledByCustomer(
                        o.statusName,
                        o.orderDate,
                        cancelWindowHours,
                        o.cancelWindowEndsAt
                      );
                      const activeLineCount = (detail?.order?.orderDetails ?? []).filter(
                        (row) => !((row.itemStatus ?? "").toLowerCase().includes("cancel"))
                      ).length;
                      const showFullOrderCancel = isFirstForOrder && orderCanCancel && activeLineCount > 1;
                      const showCancel =
                        !!line &&
                        !((line.itemStatus ?? "").toLowerCase().includes("cancel")) &&
                        orderCanCancel;
                      const itemCancelDisabled =
                        !showCancel ||
                        cancellingOrderId === o.orderId ||
                        cancellingItemKey === `${o.orderId}:${line?.orderDetailId ?? ""}`;
                      const orderCancelDisabled =
                        cancellingOrderId === o.orderId ||
                        cancellingItemKey?.startsWith(`${o.orderId}:`) === true;
                      const ship = primaryShipmentForOrder(detail);
                      const refundTrackingState = refundTrackingStateForOrder(o.statusName, detail);
                      const showRefundTracking = refundTrackingState !== "none";
                      const paymentMethod = normalizePaymentMethod(
                        o.paymentMethod ?? detail?.order?.paymentMethod
                      );
                      const isCodOrder = paymentMethod === "cod";
                      const deliveredAt = latestDeliveredAtForOrder(detail);
                      const deliveredForReturns = Number.isFinite(deliveredAt);
                      const returnWindowDays = Math.max(
                        1,
                        Number(
                          detail?.returnWindowDays ??
                            o.returnWindowDays ??
                            7
                        )
                      );
                      const withinReturnWindow = orderWithinReturnWindow(
                        deliveredAt,
                        returnWindowDays
                      );
                      const lineReturnRawStatus = line
                        ? lineReturnStatus(detail, line.orderDetailId)
                        : null;
                      const lineReturnLabel = lineReturnRawStatus
                        ? returnStatusLabel(lineReturnRawStatus)
                        : null;
                      const lineHasOpenReturnRequest = line
                        ? lineHasActiveReturn(detail, line.orderDetailId)
                        : false;
                      const showReturnWindowClosed =
                        !!line &&
                        !isCodOrder &&
                        deliveredForReturns &&
                        !withinReturnWindow &&
                        !lineHasOpenReturnRequest;
                      const lineEligibleForReturn =
                        !!line &&
                        !isCodOrder &&
                        deliveredForReturns &&
                        withinReturnWindow &&
                        !((line.itemStatus ?? "").toLowerCase().includes("cancel")) &&
                        !lineHasOpenReturnRequest;
                      const lineExchangeReq = line ? lineExchangeRequest(detail, line.orderDetailId) : null;
                      const lineExchangeLabel = lineExchangeReq
                        ? exchangeStatusLabel(lineExchangeReq.status, lineExchangeReq.replacementOrderId)
                        : null;
                      const lineHasOpenExchangeRequest = line
                        ? lineHasActiveExchange(detail, line.orderDetailId)
                        : false;
                      const categoryExchangeEligible =
                        line?.productDetails?.[0]?.categoryDetails?.[0]?.exchangeEligible === true;
                      const sizeOptions = (line?.productDetails?.[0]?.variantStock ?? []).filter(
                        (v) => v.variantId && v.variantId !== line?.variantId
                      );
                      // Exchanges swap size, never move money — unlike returns, COD orders are
                      // eligible too (mirrors request_exchange's backend validation exactly).
                      const lineEligibleForExchange =
                        !!line &&
                        deliveredForReturns &&
                        withinReturnWindow &&
                        !((line.itemStatus ?? "").toLowerCase().includes("cancel")) &&
                        !lineHasOpenExchangeRequest &&
                        !lineHasOpenReturnRequest &&
                        categoryExchangeEligible &&
                        sizeOptions.length > 0;
                      const lineKey = `${o.orderId}:${line?.orderDetailId ?? ""}`;
                      const eligibleLineIdsForOrder = (detail?.order?.orderDetails ?? [])
                        .filter((row) => {
                          const rowHasReturn = lineHasActiveReturn(
                            detail,
                            row.orderDetailId
                          );
                          return (
                            !isCodOrder &&
                            deliveredForReturns &&
                            withinReturnWindow &&
                            !((row.itemStatus ?? "").toLowerCase().includes("cancel")) &&
                            !rowHasReturn
                          );
                        })
                        .map((row) => row.orderDetailId);
                      const selectedReturnIdsForOrder =
                        returnSelectionByOrder[o.orderId] ?? [];
                      const selectedReturnIdSet = new Set(selectedReturnIdsForOrder);
                      const returnReason = returnReasonByOrder[o.orderId] ?? "";
                      const canSubmitReturn =
                        selectedReturnIdsForOrder.length > 0 &&
                        returnReason.trim().length > 0 &&
                        requestingReturnOrderId !== o.orderId;
                      return (
                        <article
                          key={key}
                          className="group grid grid-cols-[6rem_minmax(0,1fr)] items-start gap-4 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-4 shadow-[var(--shadow-subtle)] lg:flex lg:items-stretch lg:gap-6 lg:p-6"
                        >
                          <div className="relative aspect-[2/3] w-24 shrink-0 overflow-hidden rounded-md bg-[var(--color-surface-soft)] lg:aspect-auto lg:h-auto lg:min-h-[7rem]">
                            {thumbUrl ? (
                              <Image
                                src={thumbUrl}
                                alt={pres.title}
                                fill
                                className="object-cover transition duration-500 ease-out group-hover:scale-[1.03]"
                                sizes="96px"
                                unoptimized={isExternalProductImage(thumbUrl)}
                              />
                            ) : null}
                          </div>
                          <div className="min-w-0 flex-1">
                            <h2 className="font-sans text-xl font-normal text-[var(--color-ink)] lg:text-2xl">{pres.title}</h2>
                            <p className="mt-2 text-sm text-[var(--color-muted)]">{pres.orderLabel}</p>
                            <p className="mt-2 text-sm leading-relaxed text-[var(--color-muted)]">{pres.detailLine}</p>
                            <p className="mt-3 font-sans text-xl font-semibold text-[var(--color-green)] lg:text-2xl">{pres.price}</p>
                            {o.statusName ? (
                              <p className="mt-2 text-xs font-medium uppercase tracking-[0.12em] text-[var(--color-muted)]">
                                {customerOrderStatusHeadline(o.statusName, detail)}
                              </p>
                            ) : null}
                            {line && (line.itemStatus ?? "").toLowerCase().includes("cancel") ? (
                              // The order-status headline above already says "Cancelled" — no
                              // need to repeat it here too.
                              null
                            ) : showCancel ? (
                              <button data-destructive={true}
                                type="button"
                                onClick={() =>
                                  setCancelDialogItem({
                                    orderId: o.orderId,
                                    orderDetailId: line.orderDetailId,
                                  })
                                }
                                disabled={itemCancelDisabled}
                                className="mt-3 rounded-full border border-[var(--color-error)]/45 px-4 py-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-[var(--color-error)] transition hover:bg-[var(--color-error)]/10 disabled:cursor-not-allowed disabled:opacity-50"
                              >
                                {cancellingItemKey === `${o.orderId}:${line.orderDetailId}`
                                  ? "Cancelling..."
                                  : "Cancel item"}
                              </button>
                            ) : line && !deliveredForReturns ? (
                              // "Refuse delivery" only makes sense before delivery actually
                              // happens (still shipped/in-transit) — showCancel being false
                              // doesn't mean that on its own, it's also false once delivered.
                              <p className="mt-3 text-[11px] font-semibold uppercase tracking-[0.12em] text-[var(--color-muted)]">
                                Cancellation window closed. You can refuse delivery.
                              </p>
                            ) : null}
                            {RETURNS_ENABLED && line && lineEligibleForReturn ? (
                              <label className="mt-2 inline-flex cursor-pointer items-center gap-2 text-xs text-[var(--color-ink)]">
                                <input
                                  type="checkbox"
                                  checked={selectedReturnIdSet.has(line.orderDetailId)}
                                  onChange={() =>
                                    toggleReturnSelection(o.orderId, line.orderDetailId)
                                  }
                                  disabled={requestingReturnOrderId === o.orderId}
                                  aria-label={`Select line ${line.orderDetailId} for return`}
                                  className="h-4 w-4 rounded border-[var(--color-gold)]/40 text-[var(--color-ink)]"
                                />
                                Select for return
                              </label>
                            ) : null}
                            {RETURNS_ENABLED && lineReturnLabel ? (
                              <p className="mt-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-[var(--color-ink)]">
                                {lineReturnLabel}
                              </p>
                            ) : RETURNS_ENABLED && isCodOrder && line ? (
                              <p className="mt-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-[var(--color-muted)]">
                                Returns are available only for prepaid orders.
                              </p>
                            ) : RETURNS_ENABLED && showReturnWindowClosed ? (
                              <p className="mt-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-[var(--color-muted)]">
                                Return window closed.
                              </p>
                            ) : null}
                            {lineExchangeLabel ? (
                              <p className="mt-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-[var(--color-ink)]">
                                {lineExchangeLabel}
                              </p>
                            ) : line && lineEligibleForExchange ? (
                              <button
                                type="button"
                                onClick={() =>
                                  setExchangeDialogContext({
                                    lineKey,
                                    orderId: o.orderId,
                                    orderDetailId: line.orderDetailId,
                                    productName: pres.title,
                                    currentSizeName:
                                      line?.productDetails?.[0]?.variantStock?.find(
                                        (v) => v.variantId === line?.variantId
                                      )?.sizeName ?? "",
                                    sizeOptions,
                                  })
                                }
                                className="mt-2 rounded-full border border-[var(--color-gold)]/45 px-4 py-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-[var(--color-ink)] transition hover:bg-[var(--color-surface-soft)]"
                              >
                                Request exchange
                              </button>
                            ) : null}
                            {showFullOrderCancel ? (
                              <button data-destructive={true}
                                type="button"
                                onClick={() => setCancelDialogOrderId(o.orderId)}
                                disabled={orderCancelDisabled}
                                className="mt-2 rounded-full border border-[var(--color-error)]/45 px-4 py-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-[var(--color-error)] transition hover:bg-[var(--color-error)]/10 disabled:cursor-not-allowed disabled:opacity-50"
                              >
                                {cancellingOrderId === o.orderId ? "Cancelling..." : "Cancel full order"}
                              </button>
                            ) : null}
                            {RETURNS_ENABLED && isFirstForOrder && eligibleLineIdsForOrder.length > 0 ? (
                              <div className="mt-3 rounded-lg border border-[var(--color-gold)]/25 bg-[var(--color-surface-soft)] p-3">
                                <Kicker tone="accent">Request return</Kicker>
                                <textarea required maxLength={500}
                                  value={returnReason}
                                  onChange={(e) =>
                                    setReturnReasonByOrder((prev) => ({
                                      ...prev,
                                      [o.orderId]: e.target.value,
                                    }))
                                  }
                                  placeholder="Reason for return"
                                  rows={2}
                                  className="mt-2 w-full rounded-md border border-[var(--color-line)] bg-white px-3 py-2 text-sm text-[var(--color-ink)]"
                                />
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="sm"
                                  onClick={() => {
                                    void submitReturnRequest(o.orderId);
                                  }}
                                  disabled={!canSubmitReturn}
                                  className="mt-2 rounded-full"
                                >
                                  {requestingReturnOrderId === o.orderId
                                    ? "Submitting..."
                                    : "Return selected items"}
                                </Button>
                              </div>
                            ) : null}
                            {RETURNS_ENABLED && isFirstForOrder && detail?.refundSummary ? (
                              <p className="mt-2 text-xs text-[var(--color-muted)]">
                                {refundTrackingState === "processed"
                                  ? "Refunded"
                                  : refundTrackingState === "failed"
                                    ? "Refund issue (expected)"
                                    : "Estimated refund"}: {formatInrDisplay(detail.refundSummary.totalRefundFormatted)}
                                {detail.refundSummary.shippingRefundMinor > 0
                                  ? ` (items ${formatInrDisplay(detail.refundSummary.itemRefundFormatted)} + shipping ${formatInrDisplay(detail.refundSummary.shippingRefundFormatted)})`
                                  : ` (items ${formatInrDisplay(detail.refundSummary.itemRefundFormatted)})`}
                              </p>
                            ) : null}
                          </div>
                          <div className="col-span-2 flex shrink-0 flex-col items-stretch gap-2 lg:min-w-[180px]">
                            {showRefundTracking ? (
                              <RefundTrackingPanel state={refundTrackingState} />
                            ) : (
                              <FulfillmentTrackingPanel
                                fulfillmentState={detail?.fulfillmentState}
                                trackingEventsJson={ship?.trackingEventsJson}
                                awbCode={ship?.awbCode}
                              />
                            )}
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              onClick={() => {
                                setRefreshingOrderId(o.orderId);
                                void refreshOrderDetail(o.orderId).finally(() => {
                                  setRefreshingOrderId((prev) => (prev === o.orderId ? null : prev));
                                });
                              }}
                              disabled={refreshingOrderId === o.orderId}
                              className="rounded-full"
                            >
                              {refreshingOrderId === o.orderId
                                ? "Refreshing..."
                                : showRefundTracking
                                  ? "Refresh refund"
                                  : "Refresh tracking"}
                            </Button>
                            {detail?.order?.invoiceAvailable ? (
                              <Button asChild variant="outline" size="sm" className="rounded-full">
                                <a href={`/api/account/orders/${encodeURIComponent(o.orderId)}/invoice`}>
                                  Download Invoice
                                </a>
                              </Button>
                            ) : null}
                          </div>
                        </article>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          ) : (
            <div className="flex flex-col gap-8">
        {activeNav === "profile" && (
          <>
            <section className="bg-deep-feature hidden min-h-[196px] flex-col justify-center rounded-lg p-7 lg:flex">
              <HeroHeading inverse size="sm">My Profile</HeroHeading>
              <p className="mt-3 text-[var(--color-on-deep-muted)]">{displayEmail}</p>
            </section>

            <AccountCard className="mt-0 max-lg:rounded-none max-lg:border-transparent max-lg:bg-transparent max-lg:p-0 max-lg:shadow-none lg:mt-8">
              <div className="grid gap-3 lg:mt-5 lg:grid-cols-2 lg:gap-4">
                <div className="relative rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] transition focus-within:border-[var(--color-green)] focus-within:ring-2 focus-within:ring-[var(--color-focus)] max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <label htmlFor="profile-first-name" className="pointer-events-none absolute -top-2 left-3 z-10 bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">
                    First name *
                  </label>
                  <Input
                    id="profile-first-name" required maxLength={255}
                    value={profileForm.firstName}
                    onChange={(e) => setProfileForm((p) => ({ ...p, firstName: e.target.value }))}
                    className="!h-12 !rounded-lg !border-0 !bg-transparent px-3 !ring-0 focus:!bg-transparent"
                  />
                </div>
                <div className="relative rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] transition focus-within:border-[var(--color-green)] focus-within:ring-2 focus-within:ring-[var(--color-focus)] max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <label htmlFor="profile-last-name" className="pointer-events-none absolute -top-2 left-3 z-10 bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">
                    Last name
                  </label>
                  <Input
                    id="profile-last-name" maxLength={255}
                    value={profileForm.lastName}
                    onChange={(e) => setProfileForm((p) => ({ ...p, lastName: e.target.value }))}
                    className="!h-12 !rounded-lg !border-0 !bg-transparent px-3 !ring-0 focus:!bg-transparent"
                  />
                </div>

                <fieldset className="min-h-12 rounded-lg border border-[var(--color-line)] px-3 pb-1 max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <legend className="bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">Gender</legend>
                  <div className="flex flex-wrap items-center gap-4">
                    {(["male", "female", "other"] as const).map((option) => (
                      <label key={option} className="inline-flex cursor-pointer items-center gap-1.5 text-sm text-[var(--color-ink)]">
                        <input
                          type="radio"
                          name="profile-gender"
                          value={option}
                          checked={profileForm.gender === option}
                          onChange={() => setProfileForm((p) => ({ ...p, gender: option }))}
                          className="h-4 w-4 accent-[var(--color-green)]"
                        />
                        <span className="capitalize">{option}</span>
                      </label>
                    ))}
                  </div>
                </fieldset>

                <div className="relative rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] transition focus-within:border-[var(--color-green)] focus-within:ring-2 focus-within:ring-[var(--color-focus)] max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <label htmlFor="profile-dob" className="pointer-events-none absolute -top-2 left-3 z-10 bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">
                    Date of Birth
                  </label>
                  <Input
                    id="profile-dob"
                    type="date"
                    value={profileForm.dateOfBirth}
                    max={new Date().toISOString().slice(0, 10)}
                    onChange={(e) => setProfileForm((p) => ({ ...p, dateOfBirth: e.target.value }))}
                    className="!h-12 !rounded-lg !border-0 !bg-transparent px-3 !ring-0 focus:!bg-transparent"
                  />
                </div>

                <div className="relative rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] transition focus-within:border-[var(--color-green)] focus-within:ring-2 focus-within:ring-[var(--color-focus)] max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <label htmlFor="profile-mobile-number" className="pointer-events-none absolute -top-2 left-3 z-10 bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">
                    Mobile Number *
                  </label>
                  <PhoneNumberInput
                    id="profile-mobile-number"
                    value={profileForm.phoneNumber}
                    onChange={(e) => setProfileForm((p) => ({ ...p, phoneNumber: e.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20) }))}
                    className="!h-12 !rounded-lg !border-0 !bg-transparent px-3 !ring-0 focus:!bg-transparent"
                  />
                </div>

                <fieldset className="relative min-h-12 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface-soft)] px-3 pb-2 max-lg:border-[var(--color-green)]/15 max-lg:bg-white/30">
                  <legend className="bg-[var(--color-surface)] px-1.5 text-[10px] leading-4 text-[var(--color-muted)] max-lg:bg-[#F7FAF6]">Default Address</legend>
                  <button
                    type="button"
                    onClick={() => setActiveNav("addresses")}
                    className="absolute right-3 top-1 text-[10px] font-semibold text-[var(--color-green)] underline-offset-2 hover:underline"
                  >
                    Change/Edit
                  </button>
                  <p className="text-sm leading-relaxed text-[var(--color-ink)]">
                    {defaultAddress ? formatAddress(defaultAddress) : "No default address saved yet."}
                  </p>
                </fieldset>
              </div>

              <div className="mt-5 flex justify-center">
                <Button
                  type="button"
                  onClick={() => void updateProfile()}
                  disabled={!canSaveProfile || savingProfile}
                  className="w-full rounded-lg px-10 lg:w-auto"
                >
                  {savingProfile ? "Saving..." : "Save"}
                </Button>
              </div>
            </AccountCard>
          </>
        )}

        {activeNav === "addresses" && (
          <div className="space-y-8">
            <section className="bg-deep-feature hidden min-h-[196px] flex-col justify-center rounded-lg p-7 lg:flex">
              <HeroHeading inverse size="sm">Saved Addresses</HeroHeading>
            </section>

            {error && (
              <p data-error="true" id="profile-form-error" role="alert" className="rounded-lg border border-[var(--color-error)] bg-[var(--color-error)]/10 px-4 py-3 text-sm text-[var(--color-error)]">
                {error}
              </p>
            )}

            {loadingData ? (
              <RowsSkeleton label="Loading addresses" rows={3} />
            ) : addresses.length === 0 ? (
              <p className="text-sm text-[var(--color-muted)]">No addresses saved yet.</p>
            ) : (
              <ul className="grid gap-4 lg:grid-cols-2">
                {addresses.map((a) => (
                  <li
                    key={a.shippingAddressId}
                    className="flex flex-col gap-4 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-5 shadow-[var(--shadow-subtle)]"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-start gap-3">
                        <MapPin className="mt-0.5 h-4 w-4 shrink-0 text-[var(--color-gold)]" />
                        <div className="min-w-0">
                          {a.recipientName ? (
                            <p className="text-sm font-semibold text-[var(--color-ink)]">{a.recipientName}</p>
                          ) : null}
                          <p className="mt-0.5 text-sm leading-relaxed text-[var(--color-muted)]">
                            {formatAddressBody(a)}
                          </p>
                          {a.phoneNumber ? (
                            <p className="mt-1 text-xs text-[var(--color-muted)]">{a.phoneNumber}</p>
                          ) : null}
                        </div>
                      </div>
                      {a.isDefault ? (
                        <Kicker tone="accent" className="shrink-0">Default</Kicker>
                      ) : null}
                    </div>
                    <div className="flex flex-wrap items-center gap-2 border-t border-[var(--color-line)] pt-4">
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="rounded-full"
                        onClick={() => {
                          setEditingAddressId(a.shippingAddressId);
                          setAddressDialogOpen(true);
                          setForm({
                            recipientName: a.recipientName ?? "",
                            phoneNumber: a.phoneNumber ?? "",
                            country: a.country ?? "",
                            stateRegion: a.stateRegion ?? "",
                            city: a.city ?? "",
                            postalCode: a.postalCode ?? "",
                            road: a.road ?? "",
                            apartmentNoOrName: a.apartmentNoOrName ?? "",
                          });
                        }}
                      >
                        Edit
                      </Button>
                      {!a.isDefault ? (
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="rounded-full"
                          onClick={() => void setDefaultAddress(a.shippingAddressId)}
                        >
                          Make default
                        </Button>
                      ) : null}
                      <button data-destructive={true}
                        type="button"
                        onClick={() => void deleteAddress(a.shippingAddressId)}
                        className="ml-auto rounded-full border border-[var(--color-error)]/45 px-4 py-2 text-[10px] font-semibold uppercase tracking-[0.2em] text-[var(--color-error)] transition hover:bg-[var(--color-error)]/10"
                      >
                        Remove
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}

            <Button className="profile-add-address" type="button" onClick={() => {
              setEditingAddressId(null);
              setForm({ recipientName: "", phoneNumber: "", country: "India", stateRegion: "", city: "", postalCode: "", road: "", apartmentNoOrName: "" });
              setAddressDialogOpen(true);
            }}>Add address</Button>
            <Dialog open={addressDialogOpen} onOpenChange={setAddressDialogOpen}>
            <DialogContent title={editingAddressId ? "Edit address" : "Add address"} className="max-w-xl">
              {error && <p data-error="true" id="profile-address-form-error" role="alert" className="text-sm text-[var(--color-error)]">{error}</p>}
              <h3 className="font-display text-lg font-semibold text-[var(--color-ink)] lg:text-xl">
                {editingAddressId ? "Edit address" : "Add a new address"}
              </h3>

              <form onSubmit={(event) => {
                    event.preventDefault();
                    if (editingAddressId) {
                      void updateAddress(editingAddressId).then((saved) => { if (saved) { setEditingAddressId(null); setAddressDialogOpen(false); } });
                      return;
                    }
                    void addAddress().then((saved) => { if (saved) setAddressDialogOpen(false); });
                  }}>
              <div className="mt-5 grid gap-x-6 gap-y-5 lg:grid-cols-2">
                <div>
                  <label htmlFor="profile-recipient-name" className="mb-1 block text-xs text-[var(--color-muted)]">
                    Recipient name
                  </label>
                  <Input
                    id="profile-recipient-name" required maxLength={255}
                    value={form.recipientName}
                    onChange={(e) => setForm((p) => ({ ...p, recipientName: e.target.value }))}
                    aria-invalid={!!error}
                    aria-describedby={error ? "profile-address-form-error" : undefined}
                    className="h-10"
                  />
                </div>
                <div>
                  <label htmlFor="profile-phone-number" className="mb-1 block text-xs text-[var(--color-muted)]">
                    Phone number
                  </label>
                  <PhoneNumberInput
                    id="profile-phone-number" inputMode="tel" maxLength={20}
                    value={form.phoneNumber}
                    onChange={(e) => setForm((p) => ({ ...p, phoneNumber: e.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20) }))}
                    aria-invalid={!!error}
                    aria-describedby={error ? "profile-address-form-error" : undefined}
                    className="h-10"
                  />
                </div>
                <div>
                  <label htmlFor="profile-road" className="mb-1 block text-xs text-[var(--color-muted)]">
                    Road / street
                  </label>
                  <Input
                    id="profile-road" required maxLength={500}
                    value={form.road}
                    onChange={(e) => setForm((p) => ({ ...p, road: e.target.value }))}
                    aria-invalid={!!error}
                    aria-describedby={error ? "profile-address-form-error" : undefined}
                    className="h-10"
                  />
                </div>
                <div>
                  <label htmlFor="profile-apartment" className="mb-1 block text-xs text-[var(--color-muted)]">
                    Apartment / house (optional)
                  </label>
                  <Input
                    id="profile-apartment" maxLength={500}
                    value={form.apartmentNoOrName}
                    onChange={(e) => setForm((p) => ({ ...p, apartmentNoOrName: e.target.value }))}
                    className="h-10"
                  />
                </div>
                <AddressLocationFields value={form} onChange={setForm} idPrefix="profile" />
              </div>

              <div className="mt-5 flex flex-wrap items-center gap-3">
                <Button
                  type="submit"
                  disabled={!canSaveAddress || adding}
                >
                  {adding ? "Saving..." : editingAddressId ? "Update Address" : "Save Address"}
                </Button>
                <Button
                    type="button"
                    variant="outline"
                    onClick={() => setAddressDialogOpen(false)}
                  >
                    Cancel
                  </Button>
              </div>
              </form>
            </DialogContent>
            </Dialog>
          </div>
        )}

        {activeNav === "settings" && (
          <div className="space-y-8">
            <section className="bg-deep-feature hidden min-h-[196px] flex-col justify-center rounded-lg p-7 lg:flex">
              <HeroHeading inverse size="sm">Account Settings</HeroHeading>
            </section>
            <AccountCard>
              <p className="text-sm text-[var(--color-muted)]">
                Signed in as <span className="font-medium text-[var(--color-ink)]">{displayEmail}</span> via {loginMethodLabel}.
              </p>
              <Button type="button" onClick={onSignOut} className="mt-6 w-full lg:w-auto">
                Sign Out of All Devices
              </Button>
            </AccountCard>
            <AccountCard>
              <Kicker>Your data</Kicker>
              <p className="mt-3 text-sm leading-relaxed text-[var(--color-muted)]">
                Download a copy of the personal information we hold for your account (name,
                email, phone, address, and date of birth) as a JSON file.
              </p>
              <Button
                type="button"
                variant="outline"
                onClick={handleDownloadMyData}
                disabled={!accountProfile}
                className="mt-6"
              >
                Download my data
              </Button>
            </AccountCard>
          </div>
        )}

        {activeNav === "support" && (
          <div className="space-y-8">
            <section className="bg-deep-feature hidden min-h-[196px] flex-col justify-center rounded-lg p-7 lg:flex">
              <HeroHeading inverse size="sm">Support</HeroHeading>
            </section>
            <div className="grid gap-6 lg:grid-cols-2">
              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <Kicker>Order help</Kicker>
                <div className="mt-4 flex flex-wrap gap-2">
                  <Button type="button" variant="outline" size="sm" onClick={() => setActiveNav("orders")} className="rounded-full">
                    Track shipment
                  </Button>
                  <Button type="button" variant="outline" size="sm" onClick={() => setActiveNav("orders")} className="rounded-full">
                    Track refund
                  </Button>
                  <Button asChild variant="outline" size="sm" className="rounded-full">
                    <Link href="/returns-exchanges">Return policy</Link>
                  </Button>
                </div>
                <p className="mt-4 text-xs leading-6 text-[var(--color-muted)]">
                  You can cancel your order within 12 hours of placing it. After that, you can still refuse it at delivery, or contact us for help with a refund or exchange.
                </p>
              </section>

              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <Kicker>Contact options</Kicker>
                <ul className="mt-3 space-y-2 text-sm text-[var(--color-muted)]">
                  <li>
                    Email:{" "}
                    <a href="mailto:sudattasdesignerboutique@gmail.com" className="font-semibold text-[var(--color-ink)] underline-offset-2 hover:underline">
                      sudattasdesignerboutique@gmail.com
                    </a>
                  </li>
                  <li>
                    Phone/WhatsApp:{" "}
                    <a href="tel:+919073764577" className="font-semibold text-[var(--color-ink)] underline-offset-2 hover:underline">
                      +91 90737 64577
                    </a>
                  </li>
                  <li>Hours: Mon-Sat, 10:00 AM - 7:00 PM IST</li>
                  <li>Typical response: within 24 hours</li>
                </ul>
              </section>
            </div>

            <div className="grid gap-6 lg:grid-cols-2">
              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <Kicker>My recent issues</Kicker>
                {supportIssues.length === 0 ? (
                  <p className="mt-3 text-sm text-[var(--color-muted)]">No active support issues right now.</p>
                ) : (
                  <ul className="mt-3 space-y-2">
                    {supportIssues.map((i) => (
                      <li key={`${i.orderId}-${i.type}`} className="flex items-center justify-between rounded-xl border border-[var(--color-line)] bg-white px-3 py-2">
                        <span className="text-sm text-[var(--color-ink)]">
                          {i.type} issue - Order #{i.orderId}
                        </span>
                        <span className="text-xs font-semibold uppercase tracking-[0.12em] text-[var(--color-muted)]">{i.state}</span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>

              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <Kicker>Shipping info</Kicker>
                {supportLatestShipment ? (
                  <div className="mt-3 space-y-2 text-sm text-[var(--color-muted)]">
                    <p>
                      Latest shipment order: <span className="font-semibold text-[var(--color-ink)]">#{supportLatestShipment.orderId}</span>
                    </p>
                    <p>
                      Courier:{" "}
                      <span className="font-semibold text-[var(--color-ink)]">{supportLatestShipment.ship.carrier || "Pending assignment"}</span>
                    </p>
                    <p>
                      AWB: <span className="font-mono text-[var(--color-ink)]">{supportLatestShipment.ship.awbCode || "Not assigned"}</span>
                    </p>
                    <p>
                      Status:{" "}
                      <span className="font-semibold text-[var(--color-ink)]">
                        {supportLatestShipment.ship.shiprocketStatusLabel || supportLatestShipment.ship.status}
                      </span>
                    </p>
                    <p>Updated: {formatOrderDateShort(supportLatestShipment.ship.createdAt)}</p>
                  </div>
                ) : (
                  <p className="mt-3 text-sm text-[var(--color-muted)]">No shipment records yet.</p>
                )}
              </section>
            </div>

            <div className="grid gap-6 lg:grid-cols-2">
              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <Kicker>Payment and refund info</Kicker>
                <div className="mt-3 grid grid-cols-2 gap-2 text-sm">
                  <div className="rounded-xl border border-[var(--color-line)] bg-white px-3 py-2 text-[var(--color-muted)]">
                    Paid: <span className="font-semibold text-[var(--color-ink)]">{supportPaymentSummary.paid}</span>
                  </div>
                  <div className="rounded-xl border border-[var(--color-line)] bg-white px-3 py-2 text-[var(--color-muted)]">
                    Pending: <span className="font-semibold text-[var(--color-ink)]">{supportPaymentSummary.pending}</span>
                  </div>
                  <div className="rounded-xl border border-[var(--color-line)] bg-white px-3 py-2 text-[var(--color-muted)]">
                    Refunded: <span className="font-semibold text-[var(--color-ink)]">{supportPaymentSummary.refunded}</span>
                  </div>
                  <div className="rounded-xl border border-[var(--color-line)] bg-white px-3 py-2 text-[var(--color-muted)]">
                    Failed: <span className="font-semibold text-[var(--color-ink)]">{supportPaymentSummary.failed}</span>
                  </div>
                </div>
                <p className="mt-3 text-xs leading-6 text-[var(--color-muted)]">Razorpay reference IDs and refund state are visible in your order details timeline.</p>
              </section>

              <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 shadow-[var(--shadow-subtle)]">
                <form onSubmit={event => {
                  event.preventDefault();
                  if (!supportMessage.trim()) { setSupportError("Please describe your issue."); return; }
                  if (supportError) return;
                  window.location.href = supportEmailHref;
                }}>
                <Kicker>Raise a request</Kicker>
                <div className="mt-3 grid gap-2 lg:grid-cols-2">
                  <select
                    value={supportCategory}
                    onChange={(e) => setSupportCategory(e.target.value as SupportCategory)}
                    className="h-10 rounded-md border border-[var(--color-line)] bg-white px-3 text-sm text-[var(--color-ink)]"
                  >
                    <option value="order">Order</option>
                    <option value="payment">Payment</option>
                    <option value="refund">Refund</option>
                    <option value="shipping">Shipping</option>
                    <option value="account">Account</option>
                  </select>
                  <select
                    value={supportOrderId}
                    onChange={(e) => setSupportOrderId(e.target.value)}
                    className="h-10 rounded-md border border-[var(--color-line)] bg-white px-3 text-sm text-[var(--color-ink)]"
                  >
                    <option value="">Select order (optional)</option>
                    {sortedOrders.map((o) => (
                      <option key={o.orderId} value={o.orderId}>
                        Order #{o.orderId}
                      </option>
                    ))}
                  </select>
                </div>
                <textarea required maxLength={2000} aria-label="Support message"
                  value={supportMessage}
                  onChange={(e) => { setSupportMessage(e.target.value); if (supportError === "Please describe your issue.") setSupportError(""); }}
                  placeholder="Tell us what happened..."
                  className="mt-2 min-h-[92px] w-full rounded-md border border-[var(--color-line)] bg-white px-3 py-2 text-sm text-[var(--color-ink)]"
                />
                <input
                  type="file"
                  multiple
                  accept="image/*"
                  onChange={(e) => {
                    const files = Array.from(e.target.files ?? []);
                    const invalid = files.length > 5 || files.some(file => !file.type.startsWith("image/") || file.size > 5 * 1024 * 1024);
                    setSupportError(invalid ? "Choose up to 5 images, each no larger than 5 MB." : "");
                    setSupportFiles(invalid ? [] : files);
                    e.currentTarget.setCustomValidity(invalid ? "Choose up to 5 images, each no larger than 5 MB." : "");
                  }}
                  className="mt-2 block w-full text-xs text-[var(--color-muted)]"
                />
                {supportFiles.length > 0 ? (
                  <p className="mt-1 text-xs text-[var(--color-muted)]">{supportFiles.length} file(s) selected</p>
                ) : null}
                <Button
                  type="submit"
                  className="mt-3 h-auto min-h-11 max-w-full whitespace-normal rounded-full border-[var(--color-gold)] bg-[var(--color-gold)] py-3 text-center text-[var(--color-deep)] hover:border-[var(--color-gold-soft)] hover:bg-[var(--color-gold-soft)]"
                >
                  Create support email draft
                </Button>
                {supportError && <p role="alert" className="mt-2 text-sm text-[var(--color-error)]">{supportError}</p>}
                </form>
              </section>
            </div>

            <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-6 text-sm text-[var(--color-muted)] shadow-[var(--shadow-subtle)]">
              <Kicker>FAQ</Kicker>
              <ul className="mt-3 space-y-2">
                <li>Where is my order? Use Orders &gt; Refresh tracking for latest courier scan.</li>
                <li>When will refund arrive? Usually 3-7 business days after refund is processed.</li>
                <li>How do I change address? Update default address from Addresses tab before checkout.</li>
                <li>How to contact quickly? Use WhatsApp/phone during support hours for urgent issues.</li>
              </ul>
              {defaultAddress ? (
                <p className="mt-3 text-xs text-[var(--color-muted)]">Default delivery address on file: {formatAddress(defaultAddress)}</p>
              ) : null}
            </section>
          </div>
        )}
            </div>
          )}
        </div>
      </div>
    </div>
  );

  return (
    <section>
      {mainShell}
      <Dialog
        open={!!cancelDialogOrderId || !!cancelDialogItem}
        onOpenChange={(open) => {
          if (!open) {
            setCancelDialogOrderId(null);
            setCancelDialogItem(null);
          }
        }}
      >
        <DialogContent
          title=""
          className="max-w-lg border border-[var(--color-line)] bg-[var(--color-surface)] shadow-[var(--shadow-soft)] [&>div:first-of-type]:border-0 [&>div:first-of-type]:p-4 [&>div:first-of-type]:pb-0"
          contentClassName="space-y-6 px-6 pb-8 pt-2 lg:px-8"
        >
          <h2 className="text-center font-display text-2xl font-semibold leading-tight tracking-tight text-[var(--color-ink)] lg:text-[1.65rem]">
            Wait! We&apos;re sad to see you go.
          </h2>
          <p className="text-center text-sm leading-[1.7] text-[var(--color-muted)] lg:text-[0.9375rem]">
            {cancelDialogItem
              ? "Only this item will be cancelled. Shipping will not be refunded unless all items in this order are cancelled."
              : `Each piece at Sudatta's is carefully prepared to ensure it reaches you in perfect condition. If there's a specific reason for your cancellation, such as a change in size or a delivery timing concern, please let us know. We'd love the chance to make it right before we halt the process.`}
          </p>
          <div className="flex flex-col gap-3 lg:flex-row lg:gap-4">
            <Button data-destructive={true}
              type="button"
              className="h-auto min-h-11 min-w-0 flex-1 whitespace-normal py-3 text-center leading-snug"
              onClick={() => {
                setCancelDialogOrderId(null);
                setCancelDialogItem(null);
              }}
            >
              <Check className="h-5 w-5 shrink-0" strokeWidth={2.25} aria-hidden />
              Keep My Selection
            </Button>
            <Button data-destructive={true}
              type="button"
              variant="outline"
              className="h-auto min-h-11 min-w-0 flex-1 whitespace-normal py-3 text-center leading-snug"
              onClick={() => void confirmCancelOrder()}
              disabled={!cancelDialogOrderId && !cancelDialogItem}
            >
              <X className="h-5 w-5 shrink-0 opacity-80" strokeWidth={2} aria-hidden />
              Continue with Cancellation
            </Button>
          </div>
        </DialogContent>
      </Dialog>
      <Dialog
        open={!!exchangeDialogContext}
        onOpenChange={(open) => {
          if (!open) setExchangeDialogContext(null);
        }}
      >
        <DialogContent
          title="Request exchange"
          className="max-w-md border border-[var(--color-line)] bg-[var(--color-surface)] shadow-[var(--shadow-soft)]"
          contentClassName="space-y-4"
        >
          {exchangeDialogContext ? (
            (() => {
              const draft = exchangeDraftByLine[exchangeDialogContext.lineKey] ?? {
                desiredVariantId: "",
                reason: "",
              };
              const canSubmit =
                draft.desiredVariantId.trim().length > 0 &&
                draft.reason.trim().length > 0 &&
                requestingExchangeLine !== exchangeDialogContext.lineKey;
              return (
                <>
                  <div>
                    <p className="font-sans text-lg font-normal text-[var(--color-ink)]">
                      {exchangeDialogContext.productName}
                    </p>
                    {exchangeDialogContext.currentSizeName ? (
                      <p className="mt-0.5 text-sm text-[var(--color-muted)]">
                        Currently: {exchangeDialogContext.currentSizeName}
                      </p>
                    ) : null}
                  </div>
                  <label className="block text-xs font-medium text-[var(--color-muted)]">
                    New size
                    <select
                      value={draft.desiredVariantId}
                      onChange={(e) =>
                        setExchangeDraftByLine((prev) => ({
                          ...prev,
                          [exchangeDialogContext.lineKey]: { ...draft, desiredVariantId: e.target.value },
                        }))
                      }
                      className="mt-1 w-full rounded-md border border-[var(--color-line)] bg-white px-3 py-2 text-sm text-[var(--color-ink)]"
                    >
                      <option value="">Select a size</option>
                      {exchangeDialogContext.sizeOptions.map((v) => (
                        <option key={v.variantId} value={v.variantId} disabled={v.quantity === 0}>
                          {v.sizeName || "Size"}
                          {v.quantity === 0 ? " (out of stock)" : ""}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="block text-xs font-medium text-[var(--color-muted)]">
                    Reason for exchange
                    <textarea required maxLength={500}
                      value={draft.reason}
                      onChange={(e) =>
                        setExchangeDraftByLine((prev) => ({
                          ...prev,
                          [exchangeDialogContext.lineKey]: { ...draft, reason: e.target.value },
                        }))
                      }
                      placeholder="e.g. runs a size small"
                      rows={3}
                      className="mt-1 w-full rounded-md border border-[var(--color-line)] bg-white px-3 py-2 text-sm text-[var(--color-ink)]"
                    />
                  </label>
                  <div className="flex flex-col gap-3 lg:flex-row lg:gap-4">
                    <Button
                      type="button"
                      variant="outline"
                      className="h-auto min-h-11 min-w-0 flex-1 whitespace-normal py-3 text-center leading-snug"
                      onClick={() => setExchangeDialogContext(null)}
                    >
                      Cancel
                    </Button>
                    <Button
                      type="button"
                      className="h-auto min-h-11 min-w-0 flex-1 whitespace-normal py-3 text-center leading-snug"
                      onClick={() =>
                        void submitExchangeRequest(
                          exchangeDialogContext.orderId,
                          exchangeDialogContext.orderDetailId,
                          exchangeDialogContext.lineKey
                        )
                      }
                      disabled={!canSubmit}
                    >
                      {requestingExchangeLine === exchangeDialogContext.lineKey
                        ? "Submitting..."
                        : "Submit exchange"}
                    </Button>
                  </div>
                </>
              );
            })()
          ) : null}
        </DialogContent>
      </Dialog>
    </section>
  );
}
