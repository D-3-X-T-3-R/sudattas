import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { Kicker, SectionHeading } from "@/components/ui/typography";

type PageShellProps = {
  children: ReactNode;
  className?: string;
  containerClassName?: string;
  wide?: boolean;
  as?: "main" | "div";
};

/** Route content inherits remaining screen space and spacing from the app shell. */
export function PageShell({
  children,
  className,
  containerClassName,
  wide = false,
  as: Tag = "main",
}: PageShellProps) {
  return (
    <div className={cn("storefront-page bg-[var(--background)] text-[var(--foreground)]", className)}>
      <Tag
        className={cn(
          "storefront-page-content mx-auto w-full px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]",
          wide ? "max-w-[1440px]" : "max-w-[var(--container-max)]",
          containerClassName
        )}
      >
        {children}
      </Tag>
    </div>
  );
}

type SectionHeaderProps = {
  label?: string;
  title: string;
  description?: string;
  action?: ReactNode;
  className?: string;
  centered?: boolean;
  headingAs?: "h1" | "h2";
};

export function SectionHeader({
  label,
  title,
  description,
  action,
  className,
  centered = false,
  headingAs = "h2",
}: SectionHeaderProps) {
  if (centered) {
    return (
      <header className={cn("border-b border-[var(--color-line)] pb-6 lg:pb-8", className)}>
        <SectionHeading as={headingAs} className="text-center">{title}</SectionHeading>
        {action ? <div className="mt-3 flex justify-end">{action}</div> : null}
      </header>
    );
  }

  return (
    <header
      className={cn(
        "flex flex-col gap-4 border-b border-[var(--color-line)] pb-6 lg:flex-row lg:items-end lg:justify-between lg:gap-6 lg:pb-8",
        className
      )}
    >
      <div className="max-w-2xl">
        {label ? <Kicker tone="accent">{label}</Kicker> : null}
        <SectionHeading as={headingAs} className="mt-2">{title}</SectionHeading>
        {description ? (
          <p className="mt-3 text-[length:var(--fluid-intro,0.95rem)] leading-relaxed text-[var(--color-muted)] lg:text-[length:var(--fluid-intro,1rem)]">{description}</p>
        ) : null}
      </div>
      {action ? <div className="shrink-0">{action}</div> : null}
    </header>
  );
}

type SummaryCardProps = {
  title: string;
  subtitle?: string;
  children: ReactNode;
  className?: string;
};

export function SummaryCard({ title, subtitle, children, className }: SummaryCardProps) {
  return (
    <section className={cn("min-w-0 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-4 shadow-[var(--shadow-subtle)] lg:p-5", className)}>
      <div className="border-b border-[var(--color-line)] pb-3">
        <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-[var(--color-muted)]">{title}</p>
        {subtitle ? <p className="mt-1 text-sm text-[var(--color-muted)]">{subtitle}</p> : null}
      </div>
      <div className="pt-4">{children}</div>
    </section>
  );
}

type EmptyStateProps = {
  title: string;
  description: string;
  action?: ReactNode;
  className?: string;
};

export function EmptyState({ title, description, action, className }: EmptyStateProps) {
  return (
    <section className={cn("storefront-state-panel rounded-lg border border-dashed border-[var(--color-line-strong)] bg-[var(--color-surface-soft)] p-8 text-center", className)}>
      <h2 className="font-display text-2xl text-[var(--color-ink)]">{title}</h2>
      <p className="mt-2 text-sm text-[var(--color-muted)]">{description}</p>
      {action ? <div className="mt-5">{action}</div> : null}
    </section>
  );
}

type ErrorStateProps = {
  title: string;
  message: string;
  action?: ReactNode;
  className?: string;
};

export function ErrorState({ title, message, action, className }: ErrorStateProps) {
  return (
    <section role="alert" className={cn("storefront-state-panel rounded-lg border border-[var(--color-error)] bg-[var(--color-error)]/10 p-6", className)}>
      <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-[var(--color-error)]">Issue</p>
      <h2 className="mt-2 font-display text-2xl text-[var(--color-ink)]">{title}</h2>
      <p className="mt-2 text-sm text-[var(--color-error)]">{message}</p>
      {action ? <div className="mt-4">{action}</div> : null}
    </section>
  );
}
