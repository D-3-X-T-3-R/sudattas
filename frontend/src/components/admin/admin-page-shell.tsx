"use client";

import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export function AdminPageShell({
  action,
  children,
  className,
}: {
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("mx-auto w-full max-w-[1280px] space-y-6", className)}>
      {action ? <div className="flex justify-end">{action}</div> : null}
      {children}
    </div>
  );
}
