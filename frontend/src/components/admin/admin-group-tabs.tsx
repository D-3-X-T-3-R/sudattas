"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { createContext, useContext, useEffect, useRef, type ReactNode, type RefObject } from "react";
import type { AdminGroupTab } from "@/lib/admin-nav-groups";
import { AdminTabStrip, adminTabClassName } from "@/components/admin/admin-tab-strip";

const AdminTabHistory = createContext<RefObject<{ currentPath: string; previousPath: string }> | null>(null);

export function AdminTabHistoryProvider({ children }: { children: ReactNode }) {
  const pathname = usePathname() ?? "";
  const history = useRef({ currentPath: pathname, previousPath: "" });

  useEffect(() => {
    if (history.current.currentPath !== pathname) {
      history.current = { currentPath: pathname, previousPath: history.current.currentPath };
    }
  }, [pathname]);

  return <AdminTabHistory.Provider value={history}>{children}</AdminTabHistory.Provider>;
}

function activeTab(tabs: AdminGroupTab[], pathname: string) {
  return tabs.find((tab) => pathname === tab.href || pathname.startsWith(`${tab.href}/`))?.href;
}

export function AdminGroupTabs({ tabs }: { tabs: AdminGroupTab[] }) {
  const pathname = usePathname() ?? "";
  const history = useContext(AdminTabHistory);
  const selected = activeTab(tabs, pathname);
  const previous = () => {
    const entry = history?.current;
    return activeTab(tabs, (entry?.currentPath === pathname ? entry.previousPath : entry?.currentPath) ?? "");
  };

  return (
    <AdminTabStrip activeId={selected} getPreviousId={previous} role="tablist" aria-label="Section pages" className="max-w-none flex-nowrap whitespace-nowrap">
      {tabs.map((tab) => {
        const isActive = selected === tab.href;
        return (
          <Link
            key={tab.href}
            href={tab.href}
            role="tab"
            aria-selected={isActive}
            data-tab-id={tab.href}
            className={adminTabClassName(isActive, "px-2.5 text-xs sm:px-4 sm:text-sm")}
          >
            {tab.label}
          </Link>
        );
      })}
    </AdminTabStrip>
  );
}
