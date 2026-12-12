import type { ButtonHTMLAttributes, HTMLAttributes } from "react";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { cn } from "@/lib/utils";

export function adminTabClassName(active: boolean, className?: string) {
  return cn(
    "relative rounded-lg px-4 py-2.5 text-sm font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-focus)]",
    active ? "text-white" : "text-[var(--color-muted)] hover:text-[var(--color-ink)]",
    className
  );
}

export function AdminTabStrip({
  activeId,
  getPreviousId,
  className,
  children,
  ...props
}: HTMLAttributes<HTMLDivElement> & {
  activeId: string | undefined;
  getPreviousId?: () => string | undefined;
}) {
  return (
    <div
      {...props}
      className={cn(
        "relative flex w-fit max-w-full flex-wrap gap-2 rounded-xl border border-[var(--color-line)] bg-[var(--color-surface)] p-1.5 shadow-[var(--shadow-subtle)]",
        className
      )}
    >
      <SlidingTabIndicator activeId={activeId} getPreviousId={getPreviousId} className="rounded-lg bg-[var(--color-green)]" />
      {children}
    </div>
  );
}

export function AdminTabButton({
  tabId,
  active,
  className,
  role,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { tabId: string; active: boolean }) {
  return (
    <button
      {...props}
      type="button"
      role={role}
      data-tab-id={tabId}
      aria-selected={role === "tab" ? active : undefined}
      aria-pressed={role === "tab" ? undefined : active}
      className={adminTabClassName(active, className)}
    />
  );
}
