import { useId, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

type CouponCodeFieldProps = {
  value: string;
  onChange: (value: string) => void;
  appliedCouponCode?: string | null;
  /** What the applied coupon gives, such as "20% off, up to ₹1,000". */
  appliedDetail?: string | null;
  message?: string | null;
  applying?: boolean;
  onApply: () => void;
  onRemove: () => void;
  /** Link that opens the list of offers, shown beside "Add coupon". */
  offers?: ReactNode;
};

/** Coupon code entry + apply/remove, used in the bag order summary. Clicking Apply runs an
 * immediate backend check (exists/active/date-window/usage-limit/min-order) before the code is
 * ever marked "applied" — `applying` reflects that in-flight check, `message` its rejection
 * reason. Cart-scope/per-customer eligibility is checked separately, later, once applied. */
export function CouponCodeField({
  value,
  onChange,
  appliedCouponCode,
  appliedDetail,
  message,
  applying = false,
  onApply,
  onRemove,
  offers,
}: CouponCodeFieldProps) {
  const inputId = useId();
  const [opened, setOpened] = useState(false);
  const isApplied = !!appliedCouponCode && !message && !applying;
  const showField = !isApplied && (opened || !!value || !!message);

  return (
    <section aria-label="Coupon">
      {isApplied ? null : (
        <div className="-my-2 flex items-center justify-between gap-3">
          <button
            type="button"
            aria-expanded={showField}
            onClick={() => setOpened(!showField)}
            className="min-h-11 text-sm font-semibold text-[var(--color-ink)] hover:underline"
          >
            Add coupon
          </button>
          {offers}
        </div>
      )}
      {isApplied ? (
        <div className="flex items-center justify-between gap-3 rounded-md border border-[var(--color-green)]/40 bg-[var(--color-green)]/5 px-3 py-2">
          <div className="min-w-0">
            <p className="break-words text-sm font-medium text-[var(--color-green)]">
              &ldquo;{appliedCouponCode}&rdquo; applied
            </p>
            {appliedDetail ? <p className="mt-0.5 text-xs text-[var(--color-muted)]">{appliedDetail}</p> : null}
          </div>
          <button
            type="button"
            onClick={onRemove}
            className="inline-flex min-h-11 shrink-0 items-center text-sm text-[var(--color-error)] hover:underline"
          >
            Remove
          </button>
        </div>
      ) : showField ? (
        <div className="mt-3 flex min-w-0 flex-wrap items-center gap-2">
          <Input
            id={inputId}
            name="couponCode"
            type="text"
            maxLength={64}
            aria-invalid={Boolean(message)}
            value={value}
            onChange={(e) => onChange(e.target.value.toUpperCase())}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                if (value.trim()) onApply();
              }
            }}
            placeholder="Coupon code"
            aria-label="Coupon code"
            className="w-0 min-w-0 flex-[1_1_8rem] uppercase tracking-[0.04em] placeholder:normal-case"
          />
          <Button
            type="button"
            onClick={onApply}
            disabled={!value.trim() || applying}
            variant="outline" className="shrink-0"
          >
            {applying ? "Applying…" : "Apply"}
          </Button>
        </div>
      ) : null}
      {message ? (
        <p className="mt-2 text-xs leading-relaxed text-[var(--color-error)]" role="alert">
          {message}
        </p>
      ) : null}
    </section>
  );
}
