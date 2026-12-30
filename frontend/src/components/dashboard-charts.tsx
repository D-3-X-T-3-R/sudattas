"use client";

import { ChartSkeleton } from "@/components/ui/skeleton";

import { useState, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { ResponsiveBar } from "@nivo/bar";
import { Card } from "@/components/ui/card";
import { adminCardTitleClass } from "@/components/admin/admin-cards";
import { AdminTabButton, AdminTabStrip } from "@/components/admin/admin-tab-strip";
import {
  fetchAllOrdersByDateRange,
  fetchAllCustomersList,
  lastNYearsRange,
} from "@/lib/admin-queries";
import { formatInrFromPaise } from "@/lib/money";
import { AdminNumber } from "@/components/admin/admin-number";
import { cn } from "@/lib/utils";
import { NativeSelect } from "@/components/ui/native-select";
import { CHART_GRID, CHART_AXIS, CHART_PREPAID } from "@/lib/chart-colors";

type Granularity = "day" | "week" | "month" | "year";

type BarDatum = { label: string; value: number };

function parseOrderDate(orderDate: string): Date {
  const d = new Date(orderDate);
  return Number.isNaN(d.getTime()) ? new Date(0) : d;
}

function dayKey(d: Date): string {
  return d.toISOString().slice(0, 10);
}

function weekKey(d: Date): string {
  const copy = new Date(d);
  const day = copy.getDay();
  const toMonday = day === 0 ? -6 : 1 - day;
  copy.setDate(copy.getDate() + toMonday);
  return copy.toISOString().slice(0, 10);
}

function monthKey(d: Date): string {
  return d.toISOString().slice(0, 7);
}

function yearKey(d: Date): string {
  return String(d.getFullYear());
}

function formatDayLabel(isoDay: string): string {
  const d = new Date(isoDay + "T12:00:00");
  return d.toLocaleDateString("en-IN", { day: "numeric", month: "short" });
}

function formatWeekLabel(isoMonday: string): string {
  const d = new Date(isoMonday + "T12:00:00");
  const end = new Date(d);
  end.setDate(end.getDate() + 6);
  return d.toLocaleDateString("en-IN", { day: "numeric", month: "short" }) + " - " + end.toLocaleDateString("en-IN", { day: "numeric", month: "short" });
}

function formatMonthLabel(isoMonth: string): string {
  const [y, m] = isoMonth.split("-");
  const d = new Date(Number(y), Number(m) - 1, 1);
  return d.toLocaleDateString("en-IN", { month: "short", year: "2-digit" });
}

function formatYearLabel(y: string): string {
  return y;
}

function getKeyForGranularity(d: Date, g: Granularity): string {
  if (g === "day") return dayKey(d);
  if (g === "week") return weekKey(d);
  if (g === "year") return yearKey(d);
  return monthKey(d);
}

function getLabelFormatter(g: Granularity): (key: string) => string {
  if (g === "day") return formatDayLabel;
  if (g === "week") return formatWeekLabel;
  if (g === "year") return formatYearLabel;
  return formatMonthLabel;
}

function buildEmptyBuckets(g: Granularity): Record<string, number> {
  const buckets: Record<string, number> = {};
  const now = new Date();
  if (g === "day") {
    // Last 7 days including today
    for (let i = 6; i >= 0; i--) {
      const d = new Date(now);
      d.setDate(d.getDate() - i);
      buckets[dayKey(d)] = 0;
    }
  } else if (g === "week") {
    for (let i = 11; i >= 0; i--) {
      const d = new Date(now);
      d.setDate(d.getDate() - i * 7);
      buckets[weekKey(d)] = 0;
    }
  } else if (g === "year") {
    for (let i = 4; i >= 0; i--) {
      buckets[String(now.getFullYear() - i)] = 0;
    }
  } else {
    for (let i = 11; i >= 0; i--) {
      const d = new Date(now.getFullYear(), now.getMonth() - i, 1);
      buckets[monthKey(d)] = 0;
    }
  }
  return buckets;
}

function aggregateByGranularity(
  orders: { orderDate: string; totalAmountPaise: string }[],
  granularity: Granularity,
  valueFn: (o: { orderDate: string; totalAmountPaise: string }) => number
): BarDatum[] {
  const buckets = buildEmptyBuckets(granularity);
  for (const o of orders) {
    const d = parseOrderDate(o.orderDate);
    const k = getKeyForGranularity(d, granularity);
    if (buckets[k] !== undefined) buckets[k] += valueFn(o);
  }
  const format = getLabelFormatter(granularity);
  return Object.entries(buckets)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([label, value]) => ({ label: format(label), value }));
}

function aggregateCustomersByGranularity(
  customers: { createDate: string | null }[],
  granularity: Granularity
): BarDatum[] {
  const buckets = buildEmptyBuckets(granularity);
  for (const c of customers) {
    if (!c.createDate) continue;
    const d = new Date(c.createDate);
    if (Number.isNaN(d.getTime())) continue;
    const k = getKeyForGranularity(d, granularity);
    if (buckets[k] !== undefined) buckets[k]++;
  }
  const format = getLabelFormatter(granularity);
  return Object.entries(buckets)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([label, value]) => ({ label: format(label), value }));
}

// Chart chrome tokens (hairline, one step off the card surface — never the loud brand ink).

const chartTheme = {
  axis: {
    ticks: {
      text: {
        fill: CHART_AXIS,
        fontSize: 13,
      },
    },
  },
  grid: {
    line: {
      stroke: CHART_GRID,
      strokeWidth: 1,
    },
  },
};

function DeltaPill({ current, previous }: { current: number; previous: number }) {
  if (previous <= 0) return null;
  const pct = ((current - previous) / previous) * 100;
  if (!Number.isFinite(pct) || Math.abs(pct) < 0.5) return null;
  const up = pct > 0;
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-sm font-semibold",
        up ? "bg-[var(--color-green)]/10 text-[var(--color-green)]" : "bg-[var(--color-error)]/10 text-[var(--color-error)]"
      )}
    >
      {up ? "▲" : "▼"} <AdminNumber value={Math.abs(pct)} />% vs previous
    </span>
  );
}

function BarChart({
  data,
  valueFormat = (v) => String(v),
  barColor = CHART_PREPAID,
  className,
}: {
  data: BarDatum[];
  valueFormat?: (v: number) => string;
  barColor?: string;
  className?: string;
}) {
  const total = useMemo(
    () => data.reduce((s, d) => s + d.value, 0),
    [data]
  );
  const maxVal = useMemo(() => Math.max(1, ...data.map((d) => d.value)), [data]);
  const current = data[data.length - 1]?.value ?? 0;
  const previous = data[data.length - 2]?.value ?? 0;

  return (
    <div className={className}>
      <div
        style={{ height: 300, width: "100%", padding: 0 }}
      >
        <ResponsiveBar
          data={data}
          indexBy="label"
          keys={["value"]}
          valueScale={{ type: "linear", min: 0, max: maxVal, clamp: true }}
          margin={{ top: 12, right: 12, left: 52, bottom: 44 }}
          padding={0.45}
          theme={chartTheme}
          colors={[barColor]}
          borderRadius={4}
          enableLabel={false}
          axisBottom={{
            tickSize: 0,
            tickPadding: 10,
            tickRotation: -40,
          }}
          axisLeft={{
            tickSize: 0,
            tickPadding: 8,
            tickValues: 5,
          }}
          enableGridY={true}
          gridYValues={5}
          valueFormat={valueFormat}
          tooltip={({ label, value }) => (
            <div className="rounded-lg border border-[var(--color-line)] bg-white px-3.5 py-2.5 shadow-[var(--shadow-soft)]">
              <p className="text-base font-semibold text-[var(--color-ink)]"><AdminNumber value={Number(value)} format={(n) => valueFormat(Math.round(n))} /></p>
              <p className="text-sm text-[var(--color-muted)]">{label}</p>
            </div>
          )}
        />
      </div>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
        <p className="text-sm text-[var(--color-muted)]">
          Highest: <AdminNumber value={maxVal} format={(n) => valueFormat(Math.round(n))} /> · Total: <AdminNumber value={total} format={(n) => valueFormat(Math.round(n))} />
        </p>
        <DeltaPill current={current} previous={previous} />
      </div>
    </div>
  );
}

const GRANULARITY_OPTIONS: { value: Granularity; label: string }[] = [
  { value: "day", label: "By day" },
  { value: "week", label: "By week" },
  { value: "month", label: "By month" },
  { value: "year", label: "By year" },
];

type ChartId = "orders" | "revenue" | "customers";

function DashboardChartsInner() {
  const [chart, setChart] = useState<ChartId>("orders");
  const [ordersGranularity, setOrdersGranularity] = useState<Granularity>("month");
  const [revenueGranularity, setRevenueGranularity] = useState<Granularity>("day");
  const [customersGranularity, setCustomersGranularity] = useState<Granularity>("month");

  const years5 = lastNYearsRange(5);

  const { data: orders = [], isLoading: ordersLoading } = useQuery({
    queryKey: ["admin", "dashboard-orders-charts", years5],
    queryFn: () => fetchAllOrdersByDateRange(years5),
    staleTime: 2 * 60 * 1000,
  });

  const { data: customers = [], isLoading: customersLoading } = useQuery({
    queryKey: ["admin", "customers"],
    queryFn: () => fetchAllCustomersList(),
    staleTime: 2 * 60 * 1000,
  });

  const ordersData = useMemo(
    () => aggregateByGranularity(orders, ordersGranularity, () => 1),
    [orders, ordersGranularity]
  );

  const revenueData = useMemo(
    () =>
      aggregateByGranularity(orders, revenueGranularity, (o) =>
        parseInt(o.totalAmountPaise, 10) || 0
      ),
    [orders, revenueGranularity]
  );

  const customersData = useMemo(
    () => aggregateCustomersByGranularity(customers, customersGranularity),
    [customers, customersGranularity]
  );

  const formatCurrency = (paise: number) => formatInrFromPaise(paise);

  const charts = {
    orders: { label: "Orders", data: ordersData, loading: ordersLoading, format: String, color: "var(--color-green-2)", granularity: ordersGranularity, setGranularity: setOrdersGranularity },
    revenue: { label: "Revenue", data: revenueData, loading: ordersLoading, format: formatCurrency, color: "var(--color-accent-gold)", granularity: revenueGranularity, setGranularity: setRevenueGranularity },
    customers: { label: "New customers", data: customersData, loading: customersLoading, format: String, color: CHART_PREPAID, granularity: customersGranularity, setGranularity: setCustomersGranularity },
  };
  const shown = charts[chart];

  return (
    <Card className="p-4 md:p-5">
      <h2 className={cn(adminCardTitleClass, "mb-3")}>Over time</h2>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <AdminTabStrip activeId={chart} role="group" aria-label="Chart">
          {(Object.keys(charts) as ChartId[]).map((id) => (
            <AdminTabButton key={id} tabId={id} active={chart === id} onClick={() => setChart(id)}>{charts[id].label}</AdminTabButton>
          ))}
        </AdminTabStrip>
        <NativeSelect
          className="w-auto"
          value={shown.granularity}
          onChange={(e) => shown.setGranularity(e.target.value as Granularity)}
          aria-label={`${shown.label} chart granularity`}
        >
          {GRANULARITY_OPTIONS.map((opt) => <option key={opt.value} value={opt.value}>{opt.label}</option>)}
        </NativeSelect>
      </div>
      {shown.loading ? <ChartSkeleton /> : <BarChart key={chart} data={shown.data} valueFormat={shown.format} barColor={shown.color} />}
    </Card>
  );
}

export const DashboardCharts = DashboardChartsInner;
