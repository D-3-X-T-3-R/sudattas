"use client";

import { FormSkeleton } from "@/components/ui/skeleton";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import Link from "next/link";
import { useParams } from "next/navigation";
import { ArrowLeft, Package } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardTitle } from "@/components/ui/card";
import { fetchOrderStatuses } from "@/lib/admin-queries";
import {
  fetchAdminOrderById,
  updateAdminPickupTarget,
  type AdminOrderDetail,
} from "@/lib/admin-order-detail";
import { OrderDetailStatusEditor } from "@/domains/admin/orders/components/order-detail-status-editor";
import { OrderTimelineCard } from "@/domains/admin/orders/components/order-timeline-card";
import { OrderShipmentCard } from "@/domains/admin/orders/components/order-shipment-card";
import { toRouteFailureUi } from "@/lib/route-state";
import { formatOrderDate, getStatusLabel } from "@/domains/admin/orders/utils";
import { adminCardTitleClass } from "@/components/admin/admin-cards";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { StatusBadge } from "@/components/admin/status-badge";
import { Input } from "@/components/ui/input";

function toLocalDateTimeInput(iso?: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const year = d.getFullYear();
  const month = `${d.getMonth() + 1}`.padStart(2, "0");
  const day = `${d.getDate()}`.padStart(2, "0");
  const hour = `${d.getHours()}`.padStart(2, "0");
  const minute = `${d.getMinutes()}`.padStart(2, "0");
  return `${year}-${month}-${day}T${hour}:${minute}`;
}

function localDateTimeToIso(localRaw: string): string | null {
  const trimmed = localRaw.trim();
  if (!trimmed) return null;
  const parsed = new Date(trimmed);
  if (Number.isNaN(parsed.getTime())) return null;
  return parsed.toISOString();
}

// eslint-disable-next-line max-lines-per-function
export default function AdminOrderDetailPage() {
  const queryClient = useQueryClient();
  const params = useParams();
  const orderId =
    typeof params?.orderId === "string"
      ? params.orderId
      : Array.isArray(params?.orderId)
        ? params.orderId[0]
        : "";

  const { data: statuses = [] } = useQuery({
    queryKey: ["admin", "order-statuses"],
    queryFn: fetchOrderStatuses,
  });

  const {
    data: order,
    isLoading,
    isError,
    error,
    refetch,
  } = useQuery<AdminOrderDetail | null, Error>({
    queryKey: ["admin", "order", orderId],
    queryFn: () => fetchAdminOrderById(orderId),
    enabled: Boolean(orderId),
  });

  const [pickupTargetDraft, setPickupTargetDraft] = useState("");
  const [pickupTargetDirty, setPickupTargetDirty] = useState(false);
  const [pickupReasonDraft, setPickupReasonDraft] = useState("");

  const pickupTargetValue = pickupTargetDirty
    ? pickupTargetDraft
    : toLocalDateTimeInput(order?.pickupTargetAt);

  const pickupTargetMutation = useMutation({
    mutationFn: async () => {
      if (!order) throw new Error("Order not loaded");
      const pickupTargetAt = localDateTimeToIso(pickupTargetValue);
      if (!pickupTargetAt) {
        throw new Error("Pickup target must be a valid date/time");
      }
      return updateAdminPickupTarget({
        orderId: order.orderId,
        pickupTargetAt,
        reason: pickupReasonDraft.trim() || undefined,
      });
    },
    onSuccess: () => {
      setPickupTargetDirty(false);
      setPickupTargetDraft("");
      setPickupReasonDraft("");
      queryClient.invalidateQueries({ queryKey: ["admin", "order", orderId] });
      queryClient.invalidateQueries({ queryKey: ["admin", "orders"] });
    },
  });

  const errorUi = isError ? toRouteFailureUi("admin", error) : null;
  const notFound = !isLoading && !isError && orderId && order == null;

  const refundTrackingNote =
    order?.refundTrackingState === "processed"
      ? "Refund completed."
      : order?.refundTrackingState === "failed"
        ? "Refund failed. Retry refund from payment dashboard."
        : order?.refundTrackingState === "initiated"
          ? "Refund in progress at Razorpay."
          : null;

  return (
    <AdminPageShell
      action={
        <Button variant="outline" size="sm" asChild>
          <Link href="/imtheboss/orders" className="gap-1" aria-label="Back to orders">
            <ArrowLeft className="h-4 w-4" />
            Orders
          </Link>
        </Button>
      }
    >
      {!orderId ? <p className="text-sm text-[var(--color-muted)]">Invalid order link.</p> : null}

      {isLoading && orderId ? (
        <FormSkeleton label="Loading order" />
      ) : null}

      {isError && errorUi ? (
        <div className="rounded-md border border-[var(--color-gold)] bg-[var(--color-gold)]/15 px-4 py-3 text-sm text-[var(--color-gold-text)]">
          <p className="font-medium">{errorUi.title}</p>
          <p className="mt-1 text-xs">{errorUi.message}</p>
          <Button type="button" variant="outline" size="sm" className="mt-3" onClick={() => refetch()}>
            Retry
          </Button>
        </div>
      ) : null}

      {notFound ? (
        <div className="rounded-md border border-[var(--color-line)] bg-white px-4 py-8 text-center shadow-[var(--admin-card-shadow)]">
          <p className="text-sm font-medium text-[var(--color-ink)]">Order not found</p>
          <p className="mt-1 text-xs text-[var(--color-muted)]">
            It may have been removed or the id in the URL is wrong.
          </p>
          <Button type="button" variant="outline" size="sm" className="mt-4" asChild>
            <Link href="/imtheboss/orders">Return to orders</Link>
          </Button>
        </div>
      ) : null}

      {order ? (
        <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_340px] lg:grid-rows-[auto_1fr] lg:gap-6">
            <Card className="p-4 md:p-6">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <CardTitle className={adminCardTitleClass}>
                  Summary
                </CardTitle>
                <StatusBadge label={getStatusLabel(order.statusId, statuses)} />
              </div>
              <CardContent className="mt-4">
                <div className="flex flex-wrap items-baseline gap-x-8 gap-y-1 border-b border-[var(--color-line)] pb-4">
                  <div>
                    <p className="text-sm text-[var(--color-muted)]">Total</p>
                    <p className="text-2xl font-semibold text-[var(--color-ink)]"><AdminAmount paise={order.totalAmountPaise} formatted={order.totalAmountFormatted} animateFromZero /></p>
                  </div>
                  <div>
                    <p className="text-sm text-[var(--color-muted)]">Placed</p>
                    <p className="text-base text-[var(--color-ink)]">{formatOrderDate(order.orderDate)}</p>
                  </div>
                </div>
                <dl className="mt-4 grid grid-cols-2 gap-3 text-sm sm:grid-cols-3">
                  <div>
                    <dt className="text-[var(--color-muted)]">Order ID</dt>
                    <dd className="mt-0.5 text-[var(--color-ink)]">{order.orderId}</dd>
                  </div>
                  <div>
                    <dt className="text-[var(--color-muted)]">Customer ID</dt>
                    <dd className="mt-0.5 text-[var(--color-ink)]">{order.userId}</dd>
                  </div>
                  <div>
                    <dt className="text-[var(--color-muted)]">Address ID</dt>
                    <dd className="mt-0.5 text-[var(--color-ink)]">{order.shippingAddressId}</dd>
                  </div>
                </dl>
                {order.invoiceAvailable ? (
                  <Button asChild variant="outline" size="sm" className="mt-4">
                    <a href={`/api/admin/orders/${encodeURIComponent(order.orderId)}/invoice`}>
                      Download invoice
                    </a>
                  </Button>
                ) : null}
              </CardContent>
            </Card>

          {/* Second in reading order so it follows the summary on phones. */}
          <div className="space-y-5 lg:col-start-2 lg:row-span-2 lg:row-start-1 lg:space-y-6">
            <Card className="p-4 md:p-6">
              <CardTitle className={adminCardTitleClass}>
                Change status
              </CardTitle>
              <CardContent className="mt-4">
                <OrderDetailStatusEditor
                  key={`${order.orderId}-${order.statusId}`}
                  order={order}
                  statuses={statuses}
                  orderIdParam={orderId}
                />
                {refundTrackingNote ? (
                  <p className="mt-3 text-sm text-[var(--color-ink)]">{refundTrackingNote}</p>
                ) : null}
              </CardContent>
            </Card>

            <Card className="p-4 md:p-6">
              <CardTitle className={adminCardTitleClass}>
                Schedule
              </CardTitle>
              <CardContent className="mt-4 space-y-2 text-sm text-[var(--color-ink)]">
                <p className="flex justify-between gap-4">
                  <span className="text-[var(--color-muted)]">Cancel window ends</span>
                  <span className="text-right">{order.cancelWindowEndsAt ? formatOrderDate(order.cancelWindowEndsAt) : "N/A"}</span>
                </p>
                <p className="flex justify-between gap-4">
                  <span className="text-[var(--color-muted)]">Earliest booking</span>
                  <span className="text-right">{order.earliestBookingAt ? formatOrderDate(order.earliestBookingAt) : "N/A"}</span>
                </p>
                <p className="flex justify-between gap-4">
                  <span className="text-[var(--color-muted)]">Pickup target</span>
                  <span className="text-right">{order.pickupTargetAt ? formatOrderDate(order.pickupTargetAt) : "N/A"}</span>
                </p>

                <div className="mt-4 grid gap-3">
                  <label className="text-sm font-medium text-[var(--color-muted)]">
                    New pickup target
                    <Input
                      type="datetime-local"
                      value={pickupTargetValue}
                      onChange={(e) => {
                        setPickupTargetDirty(true);
                        setPickupTargetDraft(e.target.value);
                      }}
                      className="mt-1.5"
                    />
                  </label>

                  <label className="text-sm font-medium text-[var(--color-muted)]">
                    Reason
                    <Input
                      type="text"
                      value={pickupReasonDraft}
                      onChange={(e) => setPickupReasonDraft(e.target.value)}
                      placeholder="e.g. rescheduled by courier"
                      className="mt-1.5"
                    />
                  </label>

                  <Button
                    type="button"
                    variant="outline"
                    disabled={pickupTargetMutation.isPending || !pickupTargetValue.trim()}
                    onClick={() => pickupTargetMutation.mutate()}
                  >
                    {pickupTargetMutation.isPending ? "Updating..." : "Update pickup target"}
                  </Button>

                  {pickupTargetMutation.isError ? (
                    <p className="text-sm text-[var(--color-error)]">
                      {pickupTargetMutation.error instanceof Error
                        ? pickupTargetMutation.error.message
                        : "Could not update pickup target"}
                    </p>
                  ) : null}
                </div>
              </CardContent>
            </Card>
          </div>

          <div className="min-w-0 space-y-5 lg:space-y-6">
            <Card className="p-4 md:p-6">
              <CardTitle className={adminCardTitleClass}>
                Line items
              </CardTitle>
              <CardContent className="mt-4">
                {order.lines.length === 0 ? (
                  <p className="py-6 text-center text-sm text-[var(--color-muted)]">No line items.</p>
                ) : (
                  <div className="overflow-x-auto">
                    <table className="admin-table w-full border-collapse text-sm md:min-w-[640px]">
                      <caption className="sr-only">Order line items</caption>
                      <thead>
                        <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                          <th className="pb-2 pr-4 font-medium">Product</th>
                          <th className="pb-2 pr-4 font-medium">Variant</th>
                          <th className="pb-2 pr-4 font-medium">Qty</th>
                          <th className="pb-2 font-medium">Line total</th>
                        </tr>
                      </thead>
                      <tbody>
                        {order.lines.map((line) => (
                          <tr key={line.orderDetailId} className="border-b border-[var(--color-line)] last:border-0">
                            <td data-label="Product" className="py-3.5 pr-4 text-[var(--color-ink)]">
                              <div className="flex items-center gap-3">
                                <span className="relative flex h-14 w-11 shrink-0 items-center justify-center overflow-hidden rounded border border-[var(--color-line)] bg-[var(--color-surface-soft)]">
                                  <Package aria-hidden="true" className="h-4 w-4 text-[var(--color-muted)]" />
                                  {line.imageUrl && (
                                    // eslint-disable-next-line @next/next/no-img-element
                                    <img src={line.imageUrl} alt="" loading="lazy" className="absolute inset-0 h-full w-full object-cover"
                                      onError={(event) => {
                                        const image = event.currentTarget;
                                        if (line.imageFallbackUrl && image.getAttribute("src") !== line.imageFallbackUrl) {
                                          image.src = line.imageFallbackUrl;
                                        } else {
                                          image.hidden = true;
                                        }
                                      }} />
                                  )}
                                </span>
                                <span>
                                  {line.productName ?? "–"}
                                  {line.productId && (
                                    <span className="mt-0.5 block text-xs text-[var(--color-muted)]">Product #{line.productId}</span>
                                  )}
                                </span>
                              </div>
                            </td>
                            <td data-label="Variant" className="py-3.5 pr-4 text-xs text-[var(--color-muted)]">{line.variantId}</td>
                            <td data-label="Qty" className="py-3.5 pr-4 text-[var(--color-ink)]"><AdminNumber value={line.quantity} /></td>
                            <td data-label="Line total" className="py-3.5 text-[var(--color-ink)]"><AdminAmount formatted={line.priceFormatted} /></td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </CardContent>
            </Card>

            <OrderShipmentCard orderId={order.orderId} />

            <OrderTimelineCard orderId={order.orderId} events={order.events} />
          </div>

        </div>
      ) : null}
    </AdminPageShell>
  );
}
