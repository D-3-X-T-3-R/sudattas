"use client";

import { useContext, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AdminActionSlot } from "@/components/admin/admin-section-navigation";

export function AdminPageShell({ action, children }: { action?: ReactNode; children: ReactNode }) {
  const slot = useContext(AdminActionSlot);
  return (
    <div className="mx-auto w-full max-w-[1280px] space-y-5 lg:space-y-6">
      {action ? slot ? createPortal(action, slot) : <div className="flex justify-end">{action}</div> : null}
      {children}
    </div>
  );
}
