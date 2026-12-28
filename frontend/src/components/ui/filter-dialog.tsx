"use client";

import type { ReactNode } from "react";
import { SlidersHorizontal } from "lucide-react";
import { DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

export function FilterDialogTrigger({ active = false }: { active?: boolean }) {
  return <DialogTrigger asChild>
    <button type="button" aria-label="Filters" className={cn(
      "inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-md border border-[var(--color-line)] bg-[var(--color-surface)] text-[var(--color-green)] lg:hidden",
      active && "border-[var(--color-green)] bg-[var(--color-surface-soft)]",
    )}>
      <SlidersHorizontal aria-hidden="true" className="h-5 w-5" />
    </button>
  </DialogTrigger>;
}

export function FilterDialog({ children, footer, title = "Filters" }: {
  children: ReactNode;
  footer: ReactNode;
  title?: string;
}) {
  return <DialogContent title={title} titleClassName="text-base font-semibold normal-case tracking-normal text-[var(--color-ink)]"
    overlayClassName="filter-popup-overlay" className="filter-popup max-h-[90dvh] max-w-md rounded-2xl"
    closeButtonClassName="h-11 w-11 shrink-0 rounded-full border-2 border-[var(--color-green)] bg-[var(--color-green)] text-white hover:bg-[var(--color-green-2)] hover:text-white [&_svg]:size-6"
    contentClassName="flex-1" footer={footer}>
    {children}
  </DialogContent>;
}

export function StorefrontFilterDialog({ children, onReset, onApply, hasActiveFilters, title = "Filters" }: {
  children: ReactNode;
  onReset: () => void;
  onApply: () => void;
  hasActiveFilters: boolean;
  title?: string;
}) {
  return <FilterDialog title={title} footer={<div className="grid grid-cols-2 gap-3">
      <button type="button" onClick={onReset} disabled={!hasActiveFilters}
        className="min-h-11 rounded-md border border-[var(--color-green)] px-4 text-sm font-semibold text-[var(--color-green)] transition-colors hover:bg-[var(--color-surface-soft)] disabled:cursor-not-allowed disabled:border-[var(--color-line)] disabled:text-[var(--color-muted)] disabled:opacity-50">
        RESET
      </button>
      <button type="button" onClick={onApply}
        className="min-h-11 rounded-md bg-[var(--color-green)] px-4 text-sm font-semibold text-[var(--color-on-deep)]">
        APPLY
      </button>
    </div>}>
    {children}
  </FilterDialog>;
}
