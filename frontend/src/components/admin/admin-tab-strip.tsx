import type { ButtonHTMLAttributes, HTMLAttributes } from "react";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { cn } from "@/lib/utils";

export function adminTabClassName(active: boolean, className?: string) {
  return cn(
    "relative inline-flex min-h-11 shrink-0 items-center justify-center whitespace-nowrap rounded-full px-4 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-focus)]",
    // Phones: share the full width, and let two-word labels use two lines.
    "max-sm:flex-auto max-sm:whitespace-normal max-sm:px-1 max-sm:text-center max-sm:leading-tight",
    active ? "text-[var(--color-green)]" : "text-[var(--color-muted)] hover:text-[var(--color-green)]",
    className
  );
}

/** Every tab is visible on phones without swiping. Four or more tabs use 12px text there. */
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
        "admin-tab-strip relative flex w-fit max-w-full overflow-x-auto rounded-full border border-[var(--color-line)] bg-[var(--color-surface)] p-1",
        "max-sm:w-full max-sm:has-[>:nth-child(5)]:[&>[data-tab-id]]:text-xs",
        className
      )}
    >
      <SlidingTabIndicator activeId={activeId} getPreviousId={getPreviousId} className="rounded-full bg-[var(--color-green)]/10" />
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
