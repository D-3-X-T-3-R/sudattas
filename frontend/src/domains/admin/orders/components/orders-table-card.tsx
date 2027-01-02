"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useRouter } from "next/navigation";
import { Button } from "@/components/ui/button";
import type { OrderListRow } from "@/lib/admin-queries";
import { formatOrderDate, getStatusLabel } from "@/domains/admin/orders/utils";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { StatusBadge } from "@/components/admin/status-badge";

type OrdersTableCardProps = {
  isLoading: boolean;
  isError: boolean;
  errorTitle?: string;
  errorMessage?: string;
  orders: OrderListRow[];
  statuses: { statusId: string; statusName: string }[];
  page: number;
  pageSize: number;
  setPage: (updater: (prev: number) => number) => void;
};

export function OrdersTableCard({
  isLoading,
  isError,
  errorTitle,
  errorMessage,
  orders,
  statuses,
  page,
  pageSize,
  setPage,
}: OrdersTableCardProps) {
  const router = useRouter();

  return (
    <AdminTableCard title="Orders" titleHidden>
      {isLoading ? (
        <RowsSkeleton label="Loading orders" />
      ) : null}

      {isError ? (
        <div className="rounded-md border border-[var(--color-gold)] bg-[var(--color-gold)]/15 px-4 py-3 text-sm text-[var(--color-gold-text)]">
          <p className="font-medium">{errorTitle ?? "Could not load orders."}</p>
          <p className="mt-1 text-xs">{errorMessage ?? "Please try again."}</p>
        </div>
      ) : null}

      {!isLoading && !isError && orders.length === 0 ? (
        <p className="py-8 text-center text-sm text-[var(--color-muted)]">No orders in this range.</p>
      ) : null}

      {!isLoading && !isError && orders.length > 0 ? (
        <div className="space-y-4">
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[680px]">
              <caption className="sr-only">Orders list with pagination controls</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-3 pr-4 font-semibold">Order ID</th>
                  <th className="pb-3 pr-4 font-semibold">Date</th>
                  <th className="pb-3 pr-4 font-semibold">Customer ID</th>
                  <th className="pb-3 pr-4 font-semibold">Amount</th>
                  <th className="pb-3 font-semibold">Status</th>
                </tr>
              </thead>
              <tbody>
                {orders.map((order) => (
                  <tr
                    key={order.orderId}
                    role="link"
                    tabIndex={0}
                    className="cursor-pointer border-b border-[var(--color-line)] text-[var(--color-ink)] hover:bg-[var(--color-surface-soft)]"
                    onClick={() => router.push(`/imtheboss/orders/${order.orderId}`)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        router.push(`/imtheboss/orders/${order.orderId}`);
                      }
                    }}
                  >
                    <td data-label="Order ID" className="py-4 pr-4 font-medium">#{order.orderId}</td>
                    <td data-label="Date" className="py-4 pr-4">{formatOrderDate(order.orderDate)}</td>
                    <td data-label="Customer ID" className="py-4 pr-4 text-[var(--color-muted)]">{order.userId}</td>
                    <td data-label="Amount" className="py-4 pr-4 font-medium"><AdminAmount paise={order.totalAmountPaise} formatted={order.totalAmountFormatted} /></td>
                    <td data-label="Status" className="py-4">
                      <StatusBadge label={getStatusLabel(order.statusId, statuses)} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="flex items-center justify-between gap-3">
            <p className="text-sm text-[var(--color-muted)]">
              Page <AdminNumber value={page} />
            </p>
            <div className="flex gap-2">
              <Button
                type="button"
                variant="outline"
                disabled={page <= 1 || isLoading}
                onClick={() => setPage((p) => Math.max(1, p - 1))}
              >
                Previous
              </Button>
              <Button
                type="button"
                variant="outline"
                disabled={orders.length < pageSize || isLoading}
                onClick={() => setPage((p) => p + 1)}
              >
                Next
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </AdminTableCard>
  );
}
