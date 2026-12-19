"use client";

import { usePathname } from "next/navigation";
import { AdminGroupTabs } from "@/components/admin/admin-group-tabs";
import { CATALOG_GROUP_TABS, FINANCE_GROUP_TABS, ORDERS_GROUP_TABS } from "@/lib/admin-nav-groups";

export function AdminSectionNavigation() {
  const pathname = usePathname();
  const tabs = pathname === "/imtheboss/returns" ? ORDERS_GROUP_TABS
    : [CATALOG_GROUP_TABS, ORDERS_GROUP_TABS, FINANCE_GROUP_TABS]
      .find((group) => group.some((tab) => pathname === tab.href));
  if (!tabs) return null;
  return <div className="mx-auto mb-6 w-full max-w-[1280px]">
    <AdminGroupTabs tabs={tabs} />
  </div>;
}
