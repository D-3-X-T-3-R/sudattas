"use client";

import { usePathname } from "next/navigation";
import { createContext, type ReactNode } from "react";
import { AdminGroupTabs } from "@/components/admin/admin-group-tabs";
import { CATALOG_GROUP_TABS, FINANCE_GROUP_TABS, ORDERS_GROUP_TABS } from "@/lib/admin-nav-groups";

/** Space beside the page title, supplied by AdminShell, where a page puts its main action. */
export const AdminActionSlot = createContext<HTMLDivElement | null>(null);

export function AdminSectionNavigation({ children }: { children?: ReactNode }) {
  const pathname = usePathname();
  const tabs = pathname === "/imtheboss/returns" ? ORDERS_GROUP_TABS
    : [CATALOG_GROUP_TABS, ORDERS_GROUP_TABS, FINANCE_GROUP_TABS]
      .find((group) => group.some((tab) => pathname === tab.href));
  return <>
    {tabs ? <div className="mx-auto mb-5 w-full max-w-[1280px]"><AdminGroupTabs tabs={tabs} /></div> : null}
    {children}
  </>;
}
