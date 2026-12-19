"use client";

import { useState, type ReactNode } from "react";
import { SlidersHorizontal } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTrigger } from "@/components/ui/dialog";
import { FilterDialog } from "@/components/ui/filter-dialog";
import { Card, CardContent, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

function AdminCardBase({
  title,
  icon,
  children,
  className,
  contentClassName,
}: {
  title: string;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
  contentClassName?: string;
}) {
  return (
    <Card className={cn("rounded-2xl border-[var(--color-line)] bg-[var(--admin-surface-muted)] p-5 shadow-[var(--admin-card-shadow)] md:p-6", className)}>
      <CardTitle className="flex items-center gap-2.5 text-sm font-semibold normal-case tracking-normal text-[var(--color-ink)] md:text-[15px]">
        {icon}
        {title}
      </CardTitle>
      <CardContent className={cn("mt-4", contentClassName)}>{children}</CardContent>
    </Card>
  );
}

export function AdminFilterCard(props: {
  title?: string;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
  contentClassName?: string;
  preview?: ReactNode;
  actions?: ReactNode;
  onOpen?: () => void;
  onApply?: () => void;
  onReset?: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className={cn("rounded-2xl border border-[var(--color-line)] bg-[var(--admin-surface-muted)] p-4", props.className)}>
      <Dialog open={open} onOpenChange={(next) => { if (next) props.onOpen?.(); setOpen(next); }}>
        <div className="flex flex-wrap items-end gap-3">
          {props.preview}
          <DialogTrigger asChild><Button type="button" variant="outline" size="icon" className="h-11 w-11 shrink-0" aria-label="Filters">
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
    </div>
  );
}

export function AdminTableCard(props: {
  title: string;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
  contentClassName?: string;
}) {
  return (
    <AdminCardBase
      title={props.title}
      icon={props.icon}
      className={props.className}
      contentClassName={props.contentClassName}
    >
      {props.children}
    </AdminCardBase>
  );
}
