import type { ReactNode } from "react";

/** A tab's content. On phones the tab already names it, so the heading is for screen readers. */
export function ProfileSection({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title}>
      <div className="lg:mb-3 lg:flex lg:min-h-[var(--control-height)] lg:items-center lg:justify-between lg:gap-6">
        <h2 className="text-base font-semibold text-[var(--color-ink)] max-lg:sr-only">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}
