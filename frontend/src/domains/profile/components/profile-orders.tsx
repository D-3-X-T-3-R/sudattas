import { useMemo, useState } from "react";
import Link from "next/link";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/page-shell";
import { RowsSkeleton } from "@/components/ui/skeleton";
import { ExchangeDialog, type ExchangeRequestContext } from "@/domains/profile/components/exchange-dialog";
import { OrderCard } from "@/domains/profile/components/order-card";
import { ProfileSection } from "@/domains/profile/components/profile-section";
import { sortOrdersLatestFirst } from "@/domains/profile/order-helpers";
import type { AccountOrderDetailPayload, AccountOrderRow } from "@/domains/profile/order-types";

type ProfileOrdersProps = {
  loading: boolean;
  orders: AccountOrderRow[];
  orderDetailsById: Record<string, AccountOrderDetailPayload>;
  refreshOrderDetail: (orderId: string) => Promise<void>;
  cancelOrder: (orderId: string) => Promise<void>;
  cancelOrderItems: (orderId: string, orderDetailIds: string[]) => Promise<void>;
  requestReturn: (orderId: string, orderDetailIds: string[], reason: string) => Promise<void>;
  requestExchange: (orderId: string, orderDetailId: string, desiredVariantId: string, reason: string) => Promise<void>;
};

type CancelTarget = { orderId: string; orderDetailId?: string };

function cancelCopy(target: CancelTarget | null, unpaid: boolean) {
  if (target?.orderDetailId) {
    return {
      title: "Cancel this item?",
      body: "Only this item will be cancelled. Shipping will not be refunded unless all items in this order are cancelled.",
      confirm: "Yes, cancel item",
    };
  }
  return {
    title: unpaid ? "Cancel this unpaid order?" : "Cancel this order?",
    body: unpaid
      ? "You haven't paid for this order. Cancelling it puts the items back in your bag."
      : "Every item in this order will be cancelled. If you need a different size or delivery date, contact us first and we'll try to help.",
    confirm: "Yes, cancel order",
  };
}

export function ProfileOrders({
  loading,
  orders,
  orderDetailsById,
  refreshOrderDetail,
  cancelOrder,
  cancelOrderItems,
  requestReturn,
  requestExchange,
}: ProfileOrdersProps) {
  const [cancelTarget, setCancelTarget] = useState<CancelTarget | null>(null);
  const [cancelling, setCancelling] = useState<string | null>(null);
  const [refreshingOrderId, setRefreshingOrderId] = useState<string | null>(null);
  const [exchange, setExchange] = useState<ExchangeRequestContext | null>(null);
  const sortedOrders = useMemo(() => sortOrdersLatestFirst(orders), [orders]);
  const copy = cancelCopy(cancelTarget, !!cancelTarget && !!orderDetailsById[cancelTarget.orderId]?.awaitingPayment);

  const refresh = (orderId: string) => {
    setRefreshingOrderId(orderId);
    void refreshOrderDetail(orderId).finally(() => setRefreshingOrderId((current) => (current === orderId ? null : current)));
  };

  const confirmCancel = async () => {
    if (!cancelTarget) return;
    const { orderId, orderDetailId } = cancelTarget;
    setCancelTarget(null);
    setCancelling(orderDetailId ? `${orderId}:${orderDetailId}` : orderId);
    try {
      await (orderDetailId ? cancelOrderItems(orderId, [orderDetailId]) : cancelOrder(orderId));
    } finally {
      setCancelling(null);
    }
  };

  return (
    <ProfileSection title="Orders">
      {loading ? (
        <RowsSkeleton label="Loading orders" />
      ) : sortedOrders.length === 0 ? (
        <EmptyState
          title="No orders yet"
          description="When you buy something, you can track it here."
          action={<Button asChild><Link href="/collections">Start shopping</Link></Button>}
        />
      ) : (
        <div className="space-y-4">
          {sortedOrders.map((order) => (
            <OrderCard
              key={order.orderId}
              order={order}
              detail={orderDetailsById[order.orderId]}
              cancelling={cancelling}
              refreshing={refreshingOrderId === order.orderId}
              onRefresh={() => refresh(order.orderId)}
              onCancelOrder={() => setCancelTarget({ orderId: order.orderId })}
              onCancelItem={(orderDetailId) => setCancelTarget({ orderId: order.orderId, orderDetailId })}
              onExchange={setExchange}
              onReturn={(orderDetailIds, reason) => requestReturn(order.orderId, orderDetailIds, reason)}
            />
          ))}
        </div>
      )}

      <Dialog open={!!cancelTarget} onOpenChange={(open) => { if (!open) setCancelTarget(null); }}>
        <DialogContent title={copy.title} className="max-w-md">
          <p className="text-sm leading-relaxed text-[var(--color-muted)]">{copy.body}</p>
          <div className="mt-5 flex flex-wrap gap-2">
            <Button type="button" onClick={() => setCancelTarget(null)}>Keep it</Button>
            <Button type="button" variant="outline" data-destructive={true} onClick={() => void confirmCancel()}>{copy.confirm}</Button>
          </div>
        </DialogContent>
      </Dialog>
      <ExchangeDialog context={exchange} onClose={() => setExchange(null)} onSubmit={requestExchange} />
    </ProfileSection>
  );
}
