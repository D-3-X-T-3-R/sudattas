type CouponsOnlineOnlyProps = {
  /** The coupon that came off when the customer chose cash on delivery. */
  removedCode?: string | null;
  disabled: boolean;
  onPayOnline: () => void;
};

/** Takes the place of the coupon field while "Cash on delivery" is chosen. */
export function CouponsOnlineOnly({ removedCode, disabled, onPayOnline }: CouponsOnlineOnlyProps) {
  return (
    <section aria-label="Coupon">
      <div className="-my-2 flex items-center justify-between gap-3">
        <p role="status" className="min-w-0 break-words text-sm text-[var(--color-muted)]">
          {removedCode ? <><span className="font-medium text-[var(--color-ink)]">&ldquo;{removedCode}&rdquo; removed.</span>{" "}</> : null}
          Coupons work with online payment only.
        </p>
        <button
          type="button"
          disabled={disabled}
          onClick={onPayOnline}
          className="min-h-11 shrink-0 text-sm font-semibold text-[var(--color-green)] hover:underline disabled:opacity-50"
        >
          Pay online
        </button>
      </div>
    </section>
  );
}
