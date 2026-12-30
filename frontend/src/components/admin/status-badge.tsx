import { cn } from "@/lib/utils";

type StatusTone = "green" | "gold" | "blue" | "muted" | "red";

const TONE_CLASSES: Record<StatusTone, string> = {
  green: "border-[var(--color-green)]/30 bg-[var(--color-green)]/10 text-[var(--color-green)]",
  gold: "border-[var(--color-gold)] bg-[var(--color-gold)]/15 text-[var(--color-gold-text)]",
  blue: "border-[var(--color-line-strong)] bg-[var(--color-bg-muted)] text-[var(--color-ink)]",
  muted: "border-[var(--color-line)] bg-[var(--color-surface-soft)] text-[var(--color-muted)]",
  red: "border-[var(--color-error)] bg-[var(--color-error)]/10 text-[var(--color-error)]",
};

const STATUS_TONES: Record<string, StatusTone> = {
  pending: "gold",
  confirmed: "blue",
  processing: "blue",
  "processing order": "blue",
  needs_review: "gold",
  "needs review": "gold",
  shipped: "blue",
  "in transit": "blue",
  delivered: "green",
  cancelled: "red",
  refunded: "muted",
  draft: "muted",
  active: "green",
  archived: "muted",
  processed: "green",
  failed: "red",
  client_verified: "blue",
  "client verified": "blue",
  requested: "gold",
  approved: "green",
  resolved: "green",
  pending_external: "gold",
  in_transit: "blue",
  received: "blue",
  completed: "green",
  rejected: "red",
};

function toneForStatus(statusName: string): StatusTone {
  const key = statusName.trim().toLowerCase();
  return STATUS_TONES[key] ?? "muted";
}

/** Color-coded pill for order/product statuses — lets a status be read at a glance instead of parsed as text. */
export function StatusBadge({ label, className }: { label: string; className?: string }) {
  const tone = toneForStatus(label);
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-sm font-medium capitalize",
        TONE_CLASSES[tone],
        className
      )}
    >
      <span className="h-1.5 w-1.5 rounded-full bg-current" aria-hidden="true" />
      {label.replace(/_/g, " ")}
    </span>
  );
}
