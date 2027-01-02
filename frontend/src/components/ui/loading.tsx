"use client";

export function Spinner() {
  return (
    <div className="inline-flex items-center justify-center gap-2 text-xs uppercase tracking-[0.16em] text-[var(--color-muted)]">
      <span aria-hidden="true" className="h-3.5 w-3.5 motion-safe:animate-spin rounded-full border border-[var(--color-line)] border-t-[var(--color-green)]" />
      <span>Loading...</span>
    </div>
  );
}
