"use client";

import { StatsSkeleton } from "@/components/ui/skeleton";

import { AdminNumber } from "@/components/admin/admin-number";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Gauge,
  LogIn,
  PackageSearch,
  RefreshCcw,
  ShieldAlert,
  ShoppingCart,
  Truck,
  Wallet,
} from "lucide-react";
import { fetchTelemetrySummary, type TelemetrySummary } from "@/lib/admin-queries";
import { CollapsibleSection } from "@/components/admin/collapsible-section";
import { cn } from "@/lib/utils";

function pct(v: number): string {
  return `${v.toFixed(2)}%`;
}

/** Plain-language read of the same telemetry, for a non-technical shop owner glancing at the dashboard. */
function summarizeStoreHealth(data: TelemetrySummary): { ok: boolean; issues: string[] } {
  const issues: string[] = [];
  const failedLogins = data.loginFailureRate.numerator;
  if (failedLogins > 0) issues.push(`${failedLogins} failed sign-in attempt${failedLogins === 1 ? "" : "s"}`);
  if (data.checkoutFailureRate.numerator > 0) issues.push("some checkouts did not go through");
  if ((data.backendSignals?.refundFailureCount?.value ?? 0) > 0) issues.push("a refund needs attention");
  if ((data.backendSignals?.shiprocketBookingFailureCount?.value ?? 0) > 0) issues.push("a shipment could not be booked automatically");
  if ((data.backendSignals?.stuckPendingOrders?.value ?? 0) > 0) issues.push("some orders have been pending a while");
  if (data.releaseConfidence.score < 80) issues.push("overall store health is lower than usual");
  return { ok: issues.length === 0, issues };
}

export function DashboardObservability() {
  const { data, isLoading, isError, error } = useQuery({
    queryKey: ["admin", "dashboard-observability"],
    queryFn: fetchTelemetrySummary,
    staleTime: 60 * 1000,
  });

  if (isLoading) {
    return (
      <div className="rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-[var(--color-surface)] p-5">
        <StatsSkeleton label="Checking store health" />
      </div>
    );
  }

  if (isError || !data) {
    return (
      <div className="rounded-[var(--radius-panel)] border border-[var(--color-gold)] bg-[var(--color-gold)]/15 p-5 text-sm text-[var(--color-gold-text)]">
        <p data-error="true" className="font-medium">Could not load store health summary.</p>
        <p className="mt-1 text-xs">{error instanceof Error ? error.message : "Unknown error"}</p>
      </div>
    );
  }

  const health = summarizeStoreHealth(data);

  const cards = [
    {
      key: "login",
      label: "Login failure rate",
      value: <AdminNumber value={data.loginFailureRate.percent} format={pct} digitScale={100} animateFromZero />,
      hint: `${data.loginFailureRate.numerator}/${data.loginFailureRate.denominator} failed`,
      Icon: LogIn,
    },
    {
      key: "dropoff",
      label: "Cart conversion drop-off",
      value: pct(data.cartConversionDropoff.percent),
      hint: `${data.cartConversionDropoff.numerator}/${data.cartConversionDropoff.denominator} drop-off`,
      Icon: ShoppingCart,
    },
    {
      key: "checkout",
      label: "Checkout failure rate",
      value: <AdminNumber value={data.checkoutFailureRate.percent} format={pct} digitScale={100} animateFromZero />,
      hint: `${data.checkoutFailureRate.numerator}/${data.checkoutFailureRate.denominator} failed`,
      Icon: AlertTriangle,
    },
    {
      key: "payment",
      label: "Payment mismatch rate",
      value: <AdminNumber value={data.paymentMismatchRate.percent} format={pct} digitScale={100} animateFromZero />,
      hint: `${data.paymentMismatchRate.numerator}/${data.paymentMismatchRate.denominator} mismatch`,
      Icon: Activity,
    },
    {
      key: "admin",
      label: "Admin action failure rate",
      value: <AdminNumber value={data.adminActionFailureRate.percent} format={pct} digitScale={100} animateFromZero />,
      hint: `${data.adminActionFailureRate.numerator}/${data.adminActionFailureRate.denominator} failed`,
      Icon: ShieldAlert,
    },
    {
      key: "confidence",
      label: "Release confidence",
      value: <><AdminNumber value={data.releaseConfidence.score} animateFromZero />/100</>,
      hint: `Window: ${data.windowHours}h`,
      Icon: Gauge,
    },
    {
      key: "webhook-latency",
      label: "Webhook latency (avg)",
      value:
        data.webhookProcessingLatency.available && typeof data.webhookProcessingLatency.averageMs === "number"
          ? <><AdminNumber value={data.webhookProcessingLatency.averageMs} format={(value) => value.toFixed(2)} digitScale={100} animateFromZero /> ms</>
          : "N/A",
      hint:
        data.webhookProcessingLatency.available
          ? "From Rust backend processing metrics"
          : data.webhookProcessingLatency.message ?? "Unavailable",
      Icon: Activity,
    },
    {
      key: "refund-failures",
      label: "Refund failures",
      value: <AdminNumber value={data.backendSignals?.refundFailureCount?.value ?? 0} animateFromZero />,
      hint: "Refund create or reconciliation failures",
      Icon: Wallet,
    },
    {
      key: "booking-failures",
      label: "Shiprocket booking failures",
      value: <AdminNumber value={data.backendSignals?.shiprocketBookingFailureCount?.value ?? 0} animateFromZero />,
      hint: "Auto-fulfillment booking failures",
      Icon: Truck,
    },
    {
      key: "stuck-pending",
      label: "Stuck pending orders",
      value: <AdminNumber value={data.backendSignals?.stuckPendingOrders?.value ?? 0} animateFromZero />,
      hint: "Pending orders older than 15 minutes",
      Icon: PackageSearch,
    },
    {
      key: "cancel-backlog",
      label: "Cancel logistics backlog",
      value: <AdminNumber value={data.backendSignals?.cancelPendingLogisticsBacklog?.value ?? 0} animateFromZero />,
      hint: "Orders waiting for logistics cancellation retry",
      Icon: RefreshCcw,
    },
    {
      key: "outbox-backlog",
      label: "Outbox backlog",
      value: <AdminNumber value={data.backendSignals?.outboxBacklog?.value ?? 0} animateFromZero />,
      hint: "Pending notification/email events",
      Icon: Activity,
    },
  ] as const;

  return (
    <section className="space-y-4">
      <div>
        <h2 className="text-base font-semibold text-[var(--color-ink)]">Store health</h2>
        <p className="mt-0.5 text-sm text-[var(--color-muted)]">How things are running behind the scenes.</p>
      </div>

      <div
        className={cn(
          "flex items-start gap-3 rounded-[var(--radius-panel)] border p-5",
          health.ok ? "border-[var(--color-green)]/30 bg-[var(--color-green)]/10" : "border-[var(--color-gold)] bg-[var(--color-gold)]/15"
        )}
      >
        {health.ok ? (
          <CheckCircle2 className="mt-0.5 h-6 w-6 shrink-0 text-[var(--color-green)]" />
        ) : (
          <AlertTriangle className="mt-0.5 h-6 w-6 shrink-0 text-[var(--color-gold-text)]" />
        )}
        <div>
          <p className={cn("text-base font-semibold", health.ok ? "text-[var(--color-green)]" : "text-[var(--color-gold-text)]")}>
            {health.ok ? "Everything looks fine today." : "A few things could use a look."}
          </p>
          {!health.ok ? (
            <ul className="mt-2 list-disc space-y-1 pl-5 text-sm text-[var(--color-ink)]">
              {health.issues.map((issue) => (
                <li key={issue}>{issue}</li>
              ))}
            </ul>
          ) : null}
        </div>
      </div>

      <CollapsibleSection
        title="Technical details"
        description={`For your developer: raw system metrics from the last ${data.windowHours}h.`}
      >
        <div className="grid grid-cols-1 gap-3 pt-1 md:grid-cols-2 xl:grid-cols-3">
          {cards.map(({ key, label, value, hint, Icon }) => (
            <article
              key={key}
              className="rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-white p-4"
            >
              <div className="flex items-center justify-between">
                <p className="text-sm font-medium text-[var(--color-muted)]">
                  {label}
                </p>
                <Icon className="h-4 w-4 text-[var(--color-accent-gold)]" />
              </div>
              <p className="mt-3 text-2xl font-semibold tracking-tight text-[var(--color-ink)]">{value}</p>
              <p className="mt-1 text-xs text-[var(--color-muted)]">{hint}</p>
            </article>
          ))}
        </div>
      </CollapsibleSection>
    </section>
  );
}
