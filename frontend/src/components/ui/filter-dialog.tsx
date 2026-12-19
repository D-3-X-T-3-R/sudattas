"use client";

import type { ReactNode } from "react";
import { DialogContent } from "@/components/ui/dialog";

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
