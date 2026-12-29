import { useMemo } from "react";
import { ChevronDown } from "lucide-react";
import { TextAction } from "@/domains/profile/components/text-action";
import { formatCourierStepTime, fulfillmentTrackingSteps, parseShipmentTrackingJson } from "@/domains/profile/order-helpers";

type OrderTrackingProps = {
  fulfillmentState: string | undefined;
  trackingEventsJson?: string | null;
  awbCode?: string | null;
  note?: string | null;
  refreshing: boolean;
  onRefresh: () => void;
};

const DOT = {
  done: "bg-[var(--color-green)]",
  current: "bg-[var(--color-gold)]",
  pending: "bg-[var(--color-line-strong)]",
};

/** One line with the latest step; the full timeline opens on request. */
export function OrderTracking({ fulfillmentState, trackingEventsJson, awbCode, note, refreshing, onRefresh }: OrderTrackingProps) {
  const steps = useMemo(() => {
    const courier = parseShipmentTrackingJson(trackingEventsJson);
    if (courier.length === 0) {
      return fulfillmentTrackingSteps(fulfillmentState).map((step) => ({ ...step, sub: "" }));
    }
    const delivered = courier.some((step) => step.label.toLowerCase().includes("deliver"));
    return courier.map((step, index) => ({
      label: step.label,
      step: !delivered && index === courier.length - 1 ? ("current" as const) : ("done" as const),
      sub: [formatCourierStepTime(step.at), step.location?.trim()].filter(Boolean).join(" · "),
    }));
  }, [fulfillmentState, trackingEventsJson]);
  const latest = steps.filter((step) => step.step !== "pending").at(-1);

  return (
    <details className="group px-4 lg:px-6">
      <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between gap-3 text-sm [&::-webkit-details-marker]:hidden">
        <span className="min-w-0">
          <span className="font-semibold text-[var(--color-ink)]">Track order</span>
          {latest ? <span className="text-[var(--color-muted)]"> · {latest.label}</span> : null}
        </span>
        <ChevronDown className="h-4 w-4 shrink-0 text-[var(--color-muted)] transition-transform group-open:rotate-180" aria-hidden="true" />
      </summary>
      <div className="pb-2">
        <ul className="pt-1" aria-label="Delivery timeline">
          {steps.map((step, index) => (
            <li key={`${index}-${step.label}`} className="flex gap-3">
              <div className="flex flex-col items-center pt-1">
                <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${DOT[step.step]}`} aria-hidden="true" />
                {index < steps.length - 1 ? <span className="my-0.5 min-h-3 w-px flex-1 bg-[var(--color-line)]" aria-hidden="true" /> : null}
              </div>
              <div className="min-w-0 pb-3 text-sm leading-snug">
                <span className={step.step === "pending" ? "text-[var(--color-muted)]" : "text-[var(--color-ink)]"}>{step.label}</span>
                {step.step === "pending" ? <span className="sr-only"> (not yet)</span> : null}
                {step.sub ? <span className="mt-0.5 block text-xs text-[var(--color-muted)]">{step.sub}</span> : null}
              </div>
            </li>
          ))}
        </ul>
        {awbCode?.trim() ? <p className="text-xs text-[var(--color-muted)]">AWB {awbCode.trim()}</p> : null}
        {note ? <p className="mt-1 text-xs leading-relaxed text-[var(--color-muted)]">{note}</p> : null}
        <TextAction onClick={onRefresh} disabled={refreshing}>{refreshing ? "Refreshing..." : "Refresh tracking"}</TextAction>
      </div>
    </details>
  );
}
