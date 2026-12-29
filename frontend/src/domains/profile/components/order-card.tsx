import Image from "next/image";
import Link from "next/link";
import type { ReactNode } from "react";
import { Card } from "@/components/ui/card";
import { formatInrFromPaise } from "@/lib/money";
import { productPath } from "@/lib/product-url";
import { cn } from "@/lib/utils";
import type { ExchangeRequestContext } from "@/domains/profile/components/exchange-dialog";
import { OrderTracking } from "@/domains/profile/components/order-tracking";
import { ReturnRequestForm } from "@/domains/profile/components/return-request-form";
import { TextAction, textActionClass } from "@/domains/profile/components/text-action";
import { UnpaidOrderActions } from "@/domains/profile/components/unpaid-order-actions";
import type { AccountOrderDetailPayload, AccountOrderDetailRow, AccountOrderRow } from "@/domains/profile/order-types";
import {
  customerOrderStatusHeadline,
  exchangeStatusLabel,
  formatOrderDateShort,
  isExternalProductImage,
  latestDeliveredAtForOrder,
  lineExchangeRequest,
  lineHasActiveExchange,
  lineHasActiveReturn,
  lineReturnStatus,
  lineThumbnailUrl,
  normalizePaymentMethod,
  orderMayBeCancelledByCustomer,
  orderWithinReturnWindow,
  primaryShipmentForOrder,
  refundTrackingStateForOrder,
  returnStatusLabel,
} from "@/domains/profile/order-helpers";

// Temporarily disabled (2026-09-12) to test the new exchange flow in isolation, without
// returns competing for the same order line — flip back to true to re-enable. Backend
// mutations/queries are untouched by this flag; see mutation_root.rs/query_root.rs for the
// matching GraphQL-side disable.
const RETURNS_ENABLED = false;

const REFUND_NOTE = {
  initiated: "Your refund is being processed.",
  processed: "Refunded to your original payment method.",
  failed: "Your refund didn't go through. Please contact support.",
};

type OrderCardProps = {
  order: AccountOrderRow;
  detail: AccountOrderDetailPayload | undefined;
  /** The order, or `orderId:orderDetailId`, being cancelled right now. */
  cancelling: string | null;
  refreshing: boolean;
  onRefresh: () => void;
  onCancelOrder: () => void;
  onCancelItem: (orderDetailId: string) => void;
  onExchange: (context: ExchangeRequestContext) => void;
  onReturn: (orderDetailIds: string[], reason: string) => Promise<void>;
};

const isCancelled = (line: AccountOrderDetailRow) => (line.itemStatus ?? "").toLowerCase().includes("cancel");
const itemName = (line: AccountOrderDetailRow) => line.productDetails?.[0]?.name?.trim() || "Item";

function deliveryFacts(order: AccountOrderRow, detail: AccountOrderDetailPayload | undefined) {
  const deliveredAt = latestDeliveredAtForOrder(detail);
  const windowDays = Math.max(1, Number(detail?.returnWindowDays ?? order.returnWindowDays ?? 7));
  return {
    delivered: Number.isFinite(deliveredAt),
    withinWindow: orderWithinReturnWindow(deliveredAt, windowDays),
    isCod: normalizePaymentMethod(order.paymentMethod ?? detail?.order?.paymentMethod) === "cod",
  };
}

/** What to say about a refund, or null. An order nobody paid for has nothing to refund. */
function refundState(order: AccountOrderRow, detail: AccountOrderDetailPayload | undefined) {
  const state = refundTrackingStateForOrder(order.statusName, detail);
  if (state !== "initiated") return state === "none" ? null : state;
  const started =
    detail?.refundSettlementStatus?.trim().toLowerCase() === "refund_pending" ||
    (detail?.events ?? []).some((event) => (event.eventType ?? "").trim().toLowerCase() === "refund_initiated");
  return started || (detail?.paymentState ?? "").toLowerCase() === "paid" ? state : null;
}

function OrderLine({ line, facts, notes, actions }: {
  line: AccountOrderDetailRow;
  facts: string;
  notes: string[];
  actions: ReactNode;
}) {
  const name = itemName(line);
  const thumbnail = lineThumbnailUrl(line);
  const productId = line.productDetails?.[0]?.productId;
  return (
    <li className="flex gap-4 p-4 lg:px-6">
      <div className="relative aspect-[2/3] w-16 shrink-0 self-start overflow-hidden rounded-[var(--radius-sm)] bg-[var(--color-surface-soft)] lg:w-20">
        {thumbnail ? (
          <Image src={thumbnail} alt={name} fill sizes="80px" className="object-cover" unoptimized={isExternalProductImage(thumbnail)} />
        ) : null}
      </div>
      <div className="flex min-w-0 flex-1 flex-col">
        {productId ? (
          <Link href={productPath({ id: productId })} className="text-base leading-snug text-[var(--color-green)] hover:underline lg:text-lg">{name}</Link>
        ) : (
          <p className="text-base leading-snug text-[var(--color-ink)] lg:text-lg">{name}</p>
        )}
        <p className="mt-0.5 text-sm text-[var(--color-muted)]">{facts}</p>
        <p className="mt-1 text-sm font-semibold tabular-nums text-[var(--color-ink)]">{formatInrFromPaise(line.pricePaise)}</p>
        {notes.map((note) => <p key={note} className="mt-1 text-sm text-[var(--color-muted)]">{note}</p>)}
        {actions}
      </div>
    </li>
  );
}

/** One card per order: what it is, what's in it, then tracking and actions. */
export function OrderCard({
  order,
  detail,
  cancelling,
  refreshing,
  onRefresh,
  onCancelOrder,
  onCancelItem,
  onExchange,
  onReturn,
}: OrderCardProps) {
  const { orderId } = order;
  const lines = detail?.order?.orderDetails ?? [];
  const awaitingPayment = detail?.awaitingPayment ?? null;
  const status = (order.statusName ?? "").toLowerCase();
  const closed = (status.includes("cancel") && !status.includes("partially_cancelled")) || status.includes("refund");
  const canCancel = orderMayBeCancelledByCustomer(
    order.statusName,
    order.orderDate,
    Math.max(1, Number(order.cancelWindowHours ?? 12)),
    order.cancelWindowEndsAt
  );
  // An unpaid order is paid or cancelled as a whole: its amount is fixed at Razorpay.
  const canCancelWhole = canCancel && (!!awaitingPayment || lines.filter((line) => !isCancelled(line)).length > 1);
  const busy = cancelling === orderId || cancelling?.startsWith(`${orderId}:`) === true;
  const { delivered, withinWindow, isCod } = deliveryFacts(order, detail);
  const refund = refundState(order, detail);
  const shipment = primaryShipmentForOrder(detail);
  const canReturn = (line: AccountOrderDetailRow) =>
    RETURNS_ENABLED && !isCod && delivered && withinWindow && !isCancelled(line) && !lineHasActiveReturn(detail, line.orderDetailId);
  const returnable = lines.filter(canReturn);
  const cancelWhole = canCancelWhole ? (
    <TextAction destructive onClick={onCancelOrder} disabled={busy}>
      {cancelling === orderId ? "Cancelling..." : awaitingPayment ? "Cancel order" : "Cancel full order"}
    </TextAction>
  ) : null;

  const renderLine = (line: AccountOrderDetailRow) => {
    const product = line.productDetails?.[0];
    const sizeName = product?.variantStock?.find((variant) => variant.variantId === line.variantId)?.sizeName ?? "";
    const cancelled = isCancelled(line);
    const exchange = lineExchangeRequest(detail, line.orderDetailId);
    const returnStatus = lineReturnStatus(detail, line.orderDetailId);
    const sizeOptions = (product?.variantStock ?? []).filter((variant) => variant.variantId && variant.variantId !== line.variantId);
    // Exchanges swap size, never move money — unlike returns, COD orders are
    // eligible too (mirrors request_exchange's backend validation exactly).
    const canExchange =
      !exchange &&
      delivered &&
      withinWindow &&
      !cancelled &&
      !lineHasActiveExchange(detail, line.orderDetailId) &&
      !lineHasActiveReturn(detail, line.orderDetailId) &&
      product?.categoryDetails?.[0]?.exchangeEligible === true &&
      sizeOptions.length > 0;
    const canCancelItem = !awaitingPayment && !cancelled && canCancel;
    const notes = [
      cancelled && !closed ? "Cancelled" : "",
      exchange ? exchangeStatusLabel(exchange.status, exchange.replacementOrderId) : "",
      RETURNS_ENABLED && returnStatus ? returnStatusLabel(returnStatus) : "",
      RETURNS_ENABLED && !returnStatus && isCod ? "Returns are available only for prepaid orders." : "",
      RETURNS_ENABLED && !returnStatus && !isCod && delivered && !withinWindow ? "Return window closed." : "",
    ].filter(Boolean);
    return (
      <OrderLine
        key={line.orderDetailId}
        line={line}
        facts={[sizeName && sizeName.toLowerCase() !== "free size" ? `Size ${sizeName}` : "", `Qty ${Number(line.quantity) || 1}`].filter(Boolean).join(" · ")}
        notes={notes}
        actions={canCancelItem || canExchange ? (
          <div className="-mb-2 flex flex-wrap gap-x-5">
            {canCancelItem ? (
              <TextAction destructive onClick={() => onCancelItem(line.orderDetailId)} disabled={busy}>
                {cancelling === `${orderId}:${line.orderDetailId}` ? "Cancelling..." : "Cancel item"}
              </TextAction>
            ) : null}
            {canExchange ? (
              <TextAction
                onClick={() => onExchange({ orderId, orderDetailId: line.orderDetailId, productName: itemName(line), currentSizeName: sizeName, sizeOptions })}
              >
                Request exchange
              </TextAction>
            ) : null}
          </div>
        ) : null}
      />
    );
  };

  return (
    <Card role="article" aria-labelledby={`order-${orderId}`} className="divide-y divide-[var(--color-line)] p-0">
      <header className="flex flex-wrap items-start justify-between gap-x-4 gap-y-1 p-4 lg:px-6">
        <div className="whitespace-nowrap">
          <h3 id={`order-${orderId}`} className="text-base font-semibold text-[var(--color-ink)]">Order #{orderId}</h3>
          <p className="mt-0.5 text-sm tabular-nums text-[var(--color-muted)]">
            {formatOrderDateShort(order.orderDate)} · {formatInrFromPaise(order.totalAmountPaise)}
          </p>
        </div>
        <p className={cn("text-sm font-semibold", closed ? "text-[var(--color-muted)]" : awaitingPayment ? "text-[var(--color-gold-text)]" : "text-[var(--color-green)]")}>
          {customerOrderStatusHeadline(order.statusName, detail)}
        </p>
      </header>

      {lines.length > 0 ? <ul className="divide-y divide-[var(--color-line)]">{lines.map(renderLine)}</ul> : null}

      {returnable.length > 0 ? (
        <ReturnRequestForm
          orderId={orderId}
          items={returnable.map((line) => ({ orderDetailId: line.orderDetailId, name: itemName(line) }))}
          onSubmit={onReturn}
        />
      ) : null}

      {refund ? (
        <div className="flex flex-wrap items-center justify-between gap-x-5 px-4 py-1 lg:px-6">
          <p data-error={refund === "failed"} className={cn("py-2 text-sm", refund === "failed" ? "text-[var(--color-error)]" : "text-[var(--color-muted)]")}>
            {REFUND_NOTE[refund]}
          </p>
          {refund === "initiated" ? (
            <TextAction onClick={onRefresh} disabled={refreshing}>{refreshing ? "Refreshing..." : "Refresh refund"}</TextAction>
          ) : null}
        </div>
      ) : null}

      {/* Nothing ships until the order is paid, or once it is cancelled. */}
      {detail && !awaitingPayment && !closed ? (
        <OrderTracking
          fulfillmentState={detail.fulfillmentState}
          trackingEventsJson={shipment?.trackingEventsJson}
          awbCode={shipment?.awbCode}
          note={!canCancel && !delivered ? "The time to cancel has passed. You can still refuse the parcel at delivery." : null}
          refreshing={refreshing}
          onRefresh={onRefresh}
        />
      ) : null}

      {awaitingPayment ? (
        <div className="p-4 pb-2 lg:px-6">
          <UnpaidOrderActions orderId={orderId} payableUntil={awaitingPayment.payableUntil} onChanged={onRefresh}>
            {cancelWhole}
          </UnpaidOrderActions>
        </div>
      ) : cancelWhole || detail?.order?.invoiceAvailable ? (
        <div className="flex flex-wrap items-center gap-x-5 px-4 py-1 lg:px-6">
          {detail?.order?.invoiceAvailable ? (
            <a href={`/api/account/orders/${encodeURIComponent(orderId)}/invoice`} className={textActionClass}>Download invoice</a>
          ) : null}
          {cancelWhole}
        </div>
      ) : null}
    </Card>
  );
}
