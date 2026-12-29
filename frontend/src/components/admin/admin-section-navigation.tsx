"use client";

import { usePathname } from "next/navigation";
import { createContext, useContext, useState, type ReactNode } from "react";
import { AdminGroupTabs } from "@/components/admin/admin-group-tabs";
import { CATALOG_GROUP_TABS, FINANCE_GROUP_TABS, ORDERS_GROUP_TABS } from "@/lib/admin-nav-groups";

const SectionActionContainer = createContext<HTMLDivElement | null>(null);

export function useAdminSectionActionContainer() {
  return useContext(SectionActionContainer);
}

export function AdminSectionNavigation({ children }: { children?: ReactNode }) {
  const pathname = usePathname();
  const [actionContainer, setActionContainer] = useState<HTMLDivElement | null>(null);
  const tabs = pathname === "/imtheboss/returns" ? ORDERS_GROUP_TABS
    : [CATALOG_GROUP_TABS, ORDERS_GROUP_TABS, FINANCE_GROUP_TABS]
      .find((group) => group.some((tab) => pathname === tab.href));
  return <SectionActionContainer.Provider value={tabs ? actionContainer : null}>
    {tabs ? <div className="mx-auto mb-6 flex w-full max-w-[1280px] flex-wrap items-center justify-between gap-3">
      <div className="max-w-full overflow-x-auto">
        <AdminGroupTabs tabs={tabs} />
      </div>
      <div ref={setActionContainer} className="max-w-full empty:hidden" />
    </div> : null}
    {children}
  </SectionActionContainer.Provider>;
}
