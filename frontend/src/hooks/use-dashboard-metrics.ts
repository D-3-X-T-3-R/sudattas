import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { fetchAllOrdersList, fetchOrderStatuses, fetchAllProductsSummary } from "@/lib/admin-queries";

export const LOW_STOCK_THRESHOLD = 5;

function monthKey(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

/** Figures worked out from the full order and product lists. */
export function useDashboardMetrics() {
  const { data: allOrders = [], isLoading: ordersLoading } = useQuery({
    queryKey: ["admin", "orders", "all-for-stats"],
    queryFn: () => fetchAllOrdersList(),
    staleTime: 2 * 60 * 1000,
  });

  const { data: statuses = [], isLoading: statusesLoading } = useQuery({
    queryKey: ["admin", "order-statuses"],
    queryFn: fetchOrderStatuses,
  });

  const { data: productsSummary = [], isLoading: productsLoading } = useQuery({
    queryKey: ["admin", "products-summary"],
    queryFn: fetchAllProductsSummary,
    staleTime: 2 * 60 * 1000,
  });

  const metrics = useMemo(() => {
    const idToName = new Map(statuses.map((s) => [s.statusId, s.statusName.trim().toLowerCase()]));
    const totalOrders = allOrders.length;
    const totalRevenuePaise = allOrders.reduce((sum, o) => sum + (parseInt(o.totalAmountPaise, 10) || 0), 0);
    const aovPaise = totalOrders > 0 ? Math.round(totalRevenuePaise / totalOrders) : 0;

    const ordersByUser = new Map<string, number>();
    for (const o of allOrders) ordersByUser.set(o.userId, (ordersByUser.get(o.userId) ?? 0) + 1);
    const buyingCustomers = ordersByUser.size;
    const repeatCustomers = [...ordersByUser.values()].filter((c) => c > 1).length;
    const repeatRate = buyingCustomers > 0 ? (repeatCustomers / buyingCustomers) * 100 : 0;

    let delivered = 0;
    let cancelled = 0;
    for (const o of allOrders) {
      const name = idToName.get(o.statusId) ?? "";
      if (name === "delivered") delivered++;
      else if (name === "cancelled") cancelled++;
    }
    const fulfillmentRate = totalOrders > 0 ? (delivered / totalOrders) * 100 : 0;
    const cancellationRate = totalOrders > 0 ? (cancelled / totalOrders) * 100 : 0;

    const now = new Date();
    const thisMonthKey = monthKey(now);
    const lastMonthKey = monthKey(new Date(now.getFullYear(), now.getMonth() - 1, 1));
    let thisMonthRevenue = 0;
    let lastMonthRevenue = 0;
    for (const o of allOrders) {
      const d = new Date(o.orderDate);
      if (Number.isNaN(d.getTime())) continue;
      const k = monthKey(d);
      const paise = parseInt(o.totalAmountPaise, 10) || 0;
      if (k === thisMonthKey) thisMonthRevenue += paise;
      else if (k === lastMonthKey) lastMonthRevenue += paise;
    }
    const revenueGrowthPct = lastMonthRevenue > 0 ? ((thisMonthRevenue - lastMonthRevenue) / lastMonthRevenue) * 100 : null;

    const lowStockCount = productsSummary.filter((p) => {
      const isArchived = (p.productStatusId ?? "").trim() === "3";
      if (isArchived) return false;
      return p.stockQuantity != null && p.stockQuantity <= LOW_STOCK_THRESHOLD;
    }).length;

    return {
      aovPaise,
      buyingCustomers,
      repeatCustomers,
      repeatRate,
      totalOrders,
      delivered,
      cancelled,
      fulfillmentRate,
      cancellationRate,
      revenueGrowthPct,
      lowStockCount,
    };
  }, [allOrders, statuses, productsSummary]);
  return { ...metrics, isLoading: ordersLoading || statusesLoading || productsLoading };
}
