"use client";

import type { ReactNode } from "react";
import { SlidersHorizontal } from "lucide-react";
import { DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

export function FilterDialogTrigger({ active = false }: { active?: boolean }) {
  return <DialogTrigger asChild>
    <Button type="button" aria-label="Filters" variant="outline" size="icon" className={cn("text-[var(--color-green)] lg:hidden", active && "border-[var(--color-green)] bg-[var(--color-surface-soft)]")}>
      <SlidersHorizontal aria-hidden="true" className="h-5 w-5" />
    </Button>
  </DialogTrigger>;
}

export function FilterDialog({ children, footer, title = "Filters" }: {
  children: ReactNode;
  footer: ReactNode;
  title?: string;
}) {
  return <DialogContent title={title} titleClassName="text-base font-semibold normal-case tracking-normal text-[var(--color-ink)]"
    overlayClassName="filter-popup-overlay" className="filter-popup max-h-[90dvh] max-w-md rounded-2xl"
    closeButtonClassName="border-[var(--color-green)] bg-[var(--color-green)] text-white hover:bg-[var(--color-green-2)] hover:text-white [&_svg]:size-6"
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
      <Button type="button" onClick={onReset} disabled={!hasActiveFilters}
        variant="outline">
        RESET
      </Button>
      <Button type="button" onClick={onApply}
       >
        APPLY
      </Button>
    </div>}>
    {children}
  </FilterDialog>;
}
