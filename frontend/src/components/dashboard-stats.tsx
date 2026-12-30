"use client";

import type { ReactNode } from "react";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { Boxes, ChevronRight, Clock, TrendingDown, TrendingUp, Truck, type LucideIcon } from "lucide-react";
import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { adminCardTitleClass } from "@/components/admin/admin-cards";
import { Card } from "@/components/ui/card";
import { StatsSkeleton } from "@/components/ui/skeleton";
import { LOW_STOCK_THRESHOLD, useDashboardMetrics } from "@/hooks/use-dashboard-metrics";
import { fetchDashboardExtras, fetchOrderCountsByStatus } from "@/lib/admin-queries";
import { cn } from "@/lib/utils";

const ORDERS = "/imtheboss/orders";
const formatPercent = (value: number) => `${value.toFixed(0)}%`;

function AttentionLink({ href, Icon, label, hint, count }: {
  href: string; Icon: LucideIcon; label: string; hint: string; count: number;
}) {
  return (
    <li>
      <Link
        href={href}
        className="flex min-h-16 items-center gap-3 px-4 py-3 transition-colors hover:bg-[var(--color-green)]/5 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[var(--color-green)] md:px-5"
      >
        <Icon className="h-5 w-5 shrink-0 text-[var(--color-green)]" strokeWidth={1.8} aria-hidden="true" />
        <span className="min-w-0 flex-1">
          <span className="block text-sm font-semibold text-[var(--color-ink)]">{label}</span>
          <span className="block text-sm text-[var(--color-muted)]">{hint}</span>
        </span>
        <span className={cn("text-xl font-semibold", count > 0 ? "text-[var(--color-ink)]" : "text-[var(--color-muted)]")}>
          <AdminNumber value={count} animateFromZero />
        </span>
        <ChevronRight className="h-4 w-4 shrink-0 text-[var(--color-muted)]" aria-hidden="true" />
      </Link>
    </li>
  );
}

function Figure({ href, label, value, hint, large = false }: {
  href: string; label: string; value: ReactNode; hint?: ReactNode; large?: boolean;
}) {
  return (
    <Link
      href={href}
      className="block min-w-0 rounded-[var(--radius-control)] p-3 transition-colors hover:bg-[var(--color-green)]/5 focus-visible:outline-2 focus-visible:outline-[var(--color-green)]"
    >
      <span className="block text-sm text-[var(--color-muted)]">{label}</span>
      <span className={cn("mt-1 block break-words font-semibold tracking-tight text-[var(--color-ink)]", large ? "text-xl sm:text-2xl" : "text-lg")}>{value}</span>
      {hint ? <span className="mt-0.5 block text-sm text-[var(--color-muted)]">{hint}</span> : null}
    </Link>
  );
}

function Growth({ pct }: { pct: number | null }) {
  if (pct == null) return "No sales last month to compare";
  if (Math.abs(pct) < 0.5) return "Same as last month";
  const up = pct > 0;
  const Icon = up ? TrendingUp : TrendingDown;
  return (
    <span className={cn("inline-flex items-center gap-1 font-medium", up ? "text-[var(--color-green)]" : "text-[var(--color-error)]")}>
      <Icon className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
      <span>{up ? "Up" : "Down"} <AdminNumber value={Math.abs(pct)} format={formatPercent} /> on last month</span>
    </span>
  );
}

/** What needs doing first, then the shop's key figures. Each figure appears once. */
export function DashboardStats() {
  const orderCounts = useQuery({
    queryKey: ["admin", "dashboard-order-counts"],
    queryFn: fetchOrderCountsByStatus,
    staleTime: 60 * 1000,
  });
  const extras = useQuery({
    queryKey: ["admin", "dashboard-extras"],
    queryFn: fetchDashboardExtras,
    staleTime: 60 * 1000,
  });
  const metrics = useDashboardMetrics();

  if (orderCounts.isLoading || extras.isLoading || metrics.isLoading) {
    return <StatsSkeleton count={8} className="lg:grid-cols-2 xl:grid-cols-4" />;
  }

  const counts = orderCounts.data;
  const extraData = extras.data;
  if (orderCounts.isError || extras.isError || !counts || !extraData) {
    return (
      <div role="alert" className="rounded-[var(--radius-panel)] border border-[var(--color-gold)] bg-[var(--color-gold)]/15 px-4 py-3 text-sm text-[var(--color-ink)]">
        <p data-error="true" className="font-medium">Could not load dashboard stats.</p>
        <p className="mt-1">{(orderCounts.error ?? extras.error)?.message ?? "Unknown error"}</p>
      </div>
    );
  }

  const hasOrders = metrics.totalOrders > 0;
  return (
    <>
      <Card className="overflow-hidden p-0">
        <h2 className={cn(adminCardTitleClass, "px-4 pb-2 pt-4 md:px-5 md:pt-5")}>Needs attention</h2>
        <ul className="divide-y divide-[var(--color-line)] lg:grid lg:grid-cols-3 lg:divide-x lg:divide-y-0">
          <AttentionLink href={`${ORDERS}?range=all&status=pending`} Icon={Clock} label="Pending orders" hint="Waiting to be confirmed" count={counts.pending} />
          <AttentionLink href={`${ORDERS}?range=all&status=shipped`} Icon={Truck} label="In transit" hint="On the way to customers" count={counts.inTransit} />
          <AttentionLink href="/imtheboss/inventory" Icon={Boxes} label="Low stock" hint={`${LOW_STOCK_THRESHOLD} or fewer left`} count={metrics.lowStockCount} />
        </ul>
      </Card>

      <Card className="p-4 md:p-5">
        <h2 className={cn(adminCardTitleClass, "mb-2")}>Shop figures</h2>
        <div className="-mx-3 grid grid-cols-2 gap-1 lg:grid-cols-4">
          <Figure large href={`${ORDERS}?range=month`} label="Revenue this month" value={<AdminAmount formatted={extraData.revenueMtdFormatted} animateFromZero />} hint={<Growth pct={metrics.revenueGrowthPct} />} />
          <Figure large href={`${ORDERS}?range=all`} label="Total revenue" value={<AdminAmount formatted={extraData.revenueTotalFormatted} animateFromZero />} hint="All time" />
          <Figure large href={`${ORDERS}?range=all`} label="Total orders" value={<AdminNumber value={counts.total} animateFromZero />} hint="All time" />
          <Figure large href={`${ORDERS}?range=all`} label="Average order" value={hasOrders ? <AdminAmount paise={metrics.aovPaise} animateFromZero /> : "N/A"} hint="Per order" />
        </div>
        <div className="-mx-3 mt-2 grid grid-cols-2 gap-1 border-t border-[var(--color-line)] pt-2 lg:grid-cols-4">
          <Figure href="/imtheboss/customers" label="Customers" value={<AdminNumber value={extraData.customersCount} animateFromZero />} />
          <Figure href="/imtheboss/customers" label="Ordered again" value={metrics.buyingCustomers > 0 ? <AdminNumber value={metrics.repeatRate} format={formatPercent} animateFromZero /> : "N/A"}
            hint={metrics.buyingCustomers > 0 ? <><AdminNumber value={metrics.repeatCustomers} /> of <AdminNumber value={metrics.buyingCustomers} /> buyers</> : null} />
          <Figure href={`${ORDERS}?range=all&status=delivered`} label="Delivered" value={<AdminNumber value={counts.delivered} animateFromZero />}
            hint={hasOrders ? <><AdminNumber value={metrics.fulfillmentRate} format={formatPercent} /> of orders</> : null} />
          <Figure href={`${ORDERS}?range=all&status=cancelled`} label="Cancelled" value={<AdminNumber value={counts.cancelled} animateFromZero />}
            hint={hasOrders ? <><AdminNumber value={metrics.cancellationRate} format={formatPercent} /> of orders</> : null} />
        </div>
      </Card>
    </>
  );
}
