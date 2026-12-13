"use client";

import { useQuery } from "@tanstack/react-query";
import Link from "next/link";
import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import {
  ShoppingCart,
  Clock,
  CheckCircle2,
  XCircle,
  Truck,
  IndianRupee,
  Users,
  type LucideIcon,
} from "lucide-react";
import {
  fetchOrderCountsByStatus,
  fetchDashboardExtras,
  type OrderCountsByStatus,
  type DashboardExtras,
} from "@/lib/admin-queries";

const ORDER_STATS_CONFIG: Array<{
  key: keyof OrderCountsByStatus;
  label: string;
  icon: LucideIcon;
  href: string;
}> = [
  { key: "total", label: "Total orders", icon: ShoppingCart, href: "/imtheboss/orders?range=all" },
  { key: "pending", label: "Pending", icon: Clock, href: "/imtheboss/orders?range=all&status=pending" },
  { key: "delivered", label: "Delivered", icon: CheckCircle2, href: "/imtheboss/orders?range=all&status=delivered" },
  { key: "cancelled", label: "Cancelled", icon: XCircle, href: "/imtheboss/orders?range=all&status=cancelled" },
  { key: "inTransit", label: "In transit", icon: Truck, href: "/imtheboss/orders?range=all&status=shipped" },
];

const EXTRA_STATS_CONFIG: Array<{
  key: keyof DashboardExtras;
  label: string;
  icon: LucideIcon;
  href: string;
}> = [
  { key: "revenueMtdFormatted", label: "Revenue (MTD)", icon: IndianRupee, href: "/imtheboss/orders?range=month" },
  { key: "revenueTotalFormatted", label: "Revenue (Total)", icon: IndianRupee, href: "/imtheboss/orders?range=all" },
  { key: "customersCount", label: "Customers", icon: Users, href: "/imtheboss/customers" },
];

function StatCard({ label, value, Icon, href }: { label: string; value: number | string; Icon: LucideIcon; href: string }) {
  return (
    <Link href={href} className="block min-w-0 rounded-2xl border border-[var(--color-line)] bg-[var(--admin-surface-muted)] p-3 shadow-[var(--admin-card-shadow)] transition-colors hover:border-[var(--color-gold)] focus-visible:outline-2 focus-visible:outline-[var(--color-green)] sm:p-5">
      <div className="flex items-center justify-between gap-3">
        <p className="text-sm font-medium text-[var(--color-muted)]">{label}</p>
        <span className="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-[var(--color-line)] bg-white text-[var(--color-green)]">
          <Icon className="h-5 w-5" />
        </span>
      </div>
      <p className="mt-3 break-words text-xl font-semibold tracking-tight text-[var(--color-ink)] sm:text-3xl">{typeof value === "number" ? <AdminNumber value={value} animateFromZero /> : <AdminAmount formatted={value} animateFromZero />}</p>
    </Link>
  );
}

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

  const isLoading = orderCounts.isLoading || extras.isLoading;
  const isError = orderCounts.isError || extras.isError;
  const error = orderCounts.error ?? extras.error;
  const counts = orderCounts.data;
  const extraData = extras.data;

  if (isLoading) {
    return (
      <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
        {[...ORDER_STATS_CONFIG, ...EXTRA_STATS_CONFIG].map(({ label }) => (
          <div key={label} className="min-h-[104px] animate-pulse rounded-2xl border border-[var(--color-line)] bg-[var(--admin-surface-muted)]" />
        ))}
      </div>
    );
  }

  if (isError || !counts || !extraData) {
    return (
      <div className="rounded-md border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800">
        <p className="font-medium">Could not load dashboard stats.</p>
        <p className="mt-1 text-xs">{error?.message ?? "Unknown error"}</p>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
      {ORDER_STATS_CONFIG.map(({ key, label, icon: Icon, href }) => (
        <StatCard key={key} label={label} value={counts[key]} Icon={Icon} href={href} />
      ))}
      {EXTRA_STATS_CONFIG.map(({ key, label, icon: Icon, href }) => (
        <StatCard key={key} label={label} value={extraData[key]} Icon={Icon} href={href} />
      ))}
    </div>
  );
}
