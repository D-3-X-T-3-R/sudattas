"use client";

import { useState } from "react";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTabButton, AdminTabStrip } from "@/components/admin/admin-tab-strip";
import { DashboardStats } from "@/components/dashboard-stats";
import { DashboardCharts } from "@/components/dashboard-charts";
import { DashboardDonuts } from "@/components/dashboard-donuts";
import { DashboardProductPerformance } from "@/components/dashboard-product-performance";
import { DashboardPayment } from "@/components/dashboard-payment";
import { DashboardObservability } from "@/components/dashboard-observability";

const VIEWS = [
  { id: "overview", label: "Overview" },
  { id: "products", label: "Best sellers" },
  { id: "breakdown", label: "Breakdown" },
] as const;

export default function AdminDashboardPage() {
  const [view, setView] = useState<(typeof VIEWS)[number]["id"]>("overview");
  return (
    <AdminPageShell>
      <AdminTabStrip activeId={view} role="group" aria-label="Dashboard views">
        {VIEWS.map(({ id, label }) => (
          <AdminTabButton key={id} tabId={id} active={view === id} onClick={() => setView(id)}>{label}</AdminTabButton>
        ))}
      </AdminTabStrip>
      {view === "overview" ? <>
        <DashboardStats />
        <DashboardCharts />
        <DashboardObservability />
      </> : null}
      {view === "products" ? <DashboardProductPerformance /> : null}
      {view === "breakdown" ? <>
        <DashboardDonuts />
        <DashboardPayment />
      </> : null}
    </AdminPageShell>
  );
}
