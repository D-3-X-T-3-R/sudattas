"use client";
import "./admin.css";

import { usePathname } from "next/navigation";
import { AdminShell } from "@/components/admin-shell";
import { AdminTabHistoryProvider } from "@/components/admin/admin-group-tabs";
import { AppErrorBoundary } from "@/components/app-error-boundary";
import { AdminSectionNavigation } from "@/components/admin/admin-section-navigation";

const LOGIN_PATH = "/imtheboss/login";

export default function ImTheBossLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  const pathname = usePathname() ?? "";
  if (pathname === LOGIN_PATH) {
    return <>{children}</>;
  }

  return (
    <AppErrorBoundary>
      <div className="admin-root">
        <AdminTabHistoryProvider>
          <AdminShell>
            <AdminSectionNavigation>{children}</AdminSectionNavigation>
          </AdminShell>
        </AdminTabHistoryProvider>
      </div>
    </AppErrorBoundary>
  );
}
