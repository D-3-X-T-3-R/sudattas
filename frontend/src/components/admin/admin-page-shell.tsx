"use client";

import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { useAdminSectionActionContainer } from "@/components/admin/admin-section-navigation";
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
  const actionContainer = useAdminSectionActionContainer();
  return (
    <div className={cn("mx-auto w-full max-w-[1280px] space-y-6", className)}>
      {action ? actionContainer ? createPortal(action, actionContainer) : <div className="flex justify-end">{action}</div> : null}
      {children}
    </div>
  );
}
