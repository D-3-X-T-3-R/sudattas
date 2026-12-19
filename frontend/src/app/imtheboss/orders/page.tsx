"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminNumber } from "@/components/admin/admin-number";
import { Suspense, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { fetchOrdersList, fetchOrderStatuses, type OrderListRow } from "@/lib/admin-queries";
import { toRouteFailureUi } from "@/lib/route-state";
import { ListOrdered, Plus } from "lucide-react";
import { OrdersFiltersCard } from "@/domains/admin/orders/components/orders-filters-card";
import { OrdersTableCard } from "@/domains/admin/orders/components/orders-table-card";
import { downloadOrdersCsv, getDateRange } from "@/domains/admin/orders/utils";
import { DATE_PRESETS, type DatePreset } from "@/domains/admin/orders/types";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminGroupTabs } from "@/components/admin/admin-group-tabs";
import { ORDERS_GROUP_TABS } from "@/lib/admin-nav-groups";
import { Button } from "@/components/ui/button";

const MAX_ORDER_PAGE_SIZE = 100;

export default function AdminOrdersPage() {
  return <Suspense fallback={<RowsSkeleton label="Loading orders" />}><OrdersFromUrl /></Suspense>;
}

function OrdersFromUrl() {
  const params = useSearchParams();
  return <OrdersList key={params.toString()}
    userIdFromUrl={params.get("userId") ?? undefined}
    initialRange={DATE_PRESETS.find(({ key }) => key === params.get("range"))?.key ?? "30"}
    initialStatus={params.get("status")} />;
}

function OrdersList({ userIdFromUrl, initialRange, initialStatus }: {
  userIdFromUrl?: string;
  initialRange: DatePreset;
  initialStatus: string | null;
}) {
  const [datePreset, setDatePreset] = useState<DatePreset>(initialRange);
  const [statusOverride, setStatusId] = useState<string>();
  const [page, setPageRaw] = useState(1);
  const [pageSize, setPageSize] = useState(50);
  const { data: statuses = [], isPending: statusesPending } = useQuery({
    queryKey: ["admin", "order-statuses"],
    queryFn: fetchOrderStatuses,
  });
  const statusId = statusOverride ?? statuses.find(({ statusName }) => statusName.trim().toLowerCase() === initialStatus)?.statusId ?? "";

  const filters = useMemo(() => {
    const dateRange = getDateRange(datePreset);
    const safePageSize = Math.min(Math.max(pageSize, 10), MAX_ORDER_PAGE_SIZE);
    const offset = String((page - 1) * safePageSize);
    return {
      ...dateRange,
      statusId: statusId.trim() || undefined,
      userId: userIdFromUrl,
      limit: String(safePageSize),
      offset,
    };
  }, [datePreset, statusId, userIdFromUrl, page, pageSize]);

  const {
    data: orders = [],
    isLoading,
    isError,
    error,
    refetch,
  } = useQuery<OrderListRow[], Error>({
    queryKey: ["admin", "orders", filters],
    enabled: !initialStatus || !statusesPending || statusOverride !== undefined,
    queryFn: () => fetchOrdersList(filters),
  });

  const ordersErrorUi = isError ? toRouteFailureUi("admin", error) : null;

  return (
    <AdminPageShell
      action={
        <div className="flex flex-wrap items-center justify-end gap-2">
          <span className="inline-flex items-center gap-2 rounded-full border border-[var(--color-line)] bg-[var(--color-surface-soft)] px-4 py-2 text-sm font-semibold text-[var(--color-ink)]">
            <ListOrdered className="h-4 w-4" />
            <AdminNumber value={orders.length} pending={isLoading} /> orders
          </span>
          <Button variant="outline" size="sm" asChild>
            <Link href="/imtheboss/orders/new" className="gap-1">
              <Plus className="h-4 w-4" />
              Create order
            </Link>
          </Button>
        </div>
      }
    >
      <AdminGroupTabs tabs={ORDERS_GROUP_TABS} />
      <OrdersFiltersCard
        datePreset={datePreset}
        setDatePreset={setDatePreset}
        statusId={statusId}
        setStatusId={setStatusId}
        pageSize={pageSize}
        setPageSize={setPageSize}
        setPage={setPageRaw}
        statuses={statuses}
        userIdFromUrl={userIdFromUrl}
        onRefresh={() => refetch()}
        onExportCsv={() => downloadOrdersCsv(orders, statuses)}
        exportDisabled={orders.length === 0}
      />

      <OrdersTableCard
        isLoading={isLoading}
        isError={isError}
        errorTitle={ordersErrorUi?.title}
        errorMessage={ordersErrorUi?.message}
        orders={orders}
        statuses={statuses}
        page={page}
        pageSize={pageSize}
        setPage={setPageRaw}
      />
    </AdminPageShell>
  );
}
