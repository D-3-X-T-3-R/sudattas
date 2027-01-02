"use client";

import { useState, type ReactNode } from "react";
import { SlidersHorizontal } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTrigger } from "@/components/ui/dialog";
import { FilterDialog } from "@/components/ui/filter-dialog";
import { Card } from "@/components/ui/card";
import { cn } from "@/lib/utils";

export const adminCardTitleClass = "text-base font-semibold normal-case tracking-normal text-[var(--color-ink)]";

export function AdminFilterCard(props: {
  title?: string;
  children: ReactNode;
  preview?: ReactNode;
  actions?: ReactNode;
  onOpen?: () => void;
  onApply?: () => void;
  onReset?: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={(next) => { if (next) props.onOpen?.(); setOpen(next); }}>
        <div className="flex flex-wrap items-end gap-3">
          {props.preview}
          <DialogTrigger asChild><Button type="button" variant="outline" size="icon" className="shrink-0" aria-label="Filters">
            <SlidersHorizontal aria-hidden="true" className="h-5 w-5" />
          </Button></DialogTrigger>
          {props.actions}
        </div>
        <FilterDialog title={props.title} footer={<div className="flex flex-wrap gap-3">
          {props.onReset && <Button type="button" variant="outline" className="flex-1" onClick={props.onReset}>Reset</Button>}
          <Button type="button" className="flex-1" onClick={() => { props.onApply?.(); setOpen(false); }}>Apply</Button>
        </div>}>
          {props.children}
        </FilterDialog>
      </Dialog>
  );
}

export function AdminTableCard({
  title,
  titleHidden = false,
  action,
  children,
  className,
}: {
  title: string;
  /** For a card that is the whole page: the page title already says this. */
  titleHidden?: boolean;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <Card className={cn("p-4 md:p-6", className)}>
      <div className={cn("mb-4 flex flex-wrap items-center justify-between gap-3", titleHidden && !action && "sr-only")}>
        <h2 className={cn(adminCardTitleClass, titleHidden && "sr-only")}>{title}</h2>
        {action}
      </div>
      {children}
    </Card>
  );
}

/** Label above any small form control. */
export function AdminField({ label, className, children }: { label: string; className?: string; children: ReactNode }) {
  return (
    <label className={cn("block w-full text-sm font-medium text-[var(--color-muted)]", className)}>
      <span className="mb-1.5 block">{label}</span>
      {children}
    </label>
  );
}
