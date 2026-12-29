"use client";

import { useEffect, useRef, useState } from "react";
import { useLockBodyScroll } from "@/hooks/use-lock-body-scroll";
import Link from "next/link";
import Image from "next/image";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { useParams, usePathname } from "next/navigation";
import { signOut } from "next-auth/react";
import type { LucideIcon } from "lucide-react";
import {
  LayoutDashboard,
  Package,
  ShoppingCart,
  Users,
  Settings,
  Menu,
  X,
  LogOut,
  ExternalLink,
  MessageSquareText,
  ScrollText,
  Mail,
  Tag,
  IndianRupee,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { publicEnv } from "@/lib/env/public";

const ADMIN_BASE = "/imtheboss";
const STORE_URL = publicEnv.NEXT_PUBLIC_STORE_URL || "/";

interface NavItem {
  href: string;
  icon: LucideIcon;
  label: string;
  /** Other routes that should also highlight this item — grouped pages reached via its
   * in-page tab bar (see AdminGroupTabs) rather than a sidebar entry of their own. */
  match?: string[];
}

const NAV: NavItem[] = [
  { href: `${ADMIN_BASE}`, icon: LayoutDashboard, label: "Dashboard" },
  {
    href: `${ADMIN_BASE}/orders`,
    icon: ShoppingCart,
    label: "Orders",
    match: [`${ADMIN_BASE}/shipments`, `${ADMIN_BASE}/returns`, `${ADMIN_BASE}/exchanges`],
  },
  {
    href: `${ADMIN_BASE}/products`,
    icon: Package,
    label: "Products",
    match: [`${ADMIN_BASE}/inventory`],
  },
  { href: `${ADMIN_BASE}/coupons`, icon: Tag, label: "Coupons" },
  { href: `${ADMIN_BASE}/customers`, icon: Users, label: "Customers" },
  { href: `${ADMIN_BASE}/reviews`, icon: MessageSquareText, label: "Reviews" },
  {
    href: `${ADMIN_BASE}/payments`,
    icon: IndianRupee,
    label: "Payments",
    match: [`${ADMIN_BASE}/refunds`, `${ADMIN_BASE}/transactions`],
  },
  { href: `${ADMIN_BASE}/newsletter`, icon: Mail, label: "Newsletter" },
  { href: `${ADMIN_BASE}/activity-log`, icon: ScrollText, label: "Activity log" },
  { href: `${ADMIN_BASE}/settings`, icon: Settings, label: "Settings" },
];

function getTitle(pathname: string, orderId?: string): string {
  const segment =
    pathname === ADMIN_BASE || pathname === `${ADMIN_BASE}/`
      ? "dashboard"
      : pathname.replace(new RegExp(`^${ADMIN_BASE}/?`), "");
  if (segment === "orders/new") return "Create order";
  if (segment.startsWith("orders/")) return orderId ? `Order #${orderId}` : "Order details";

  const titles: Record<string, string> = {
    dashboard: "Dashboard",
    orders: "Orders",
    shipments: "Shipments",
    products: "Products",
    coupons: "Coupons",
    inventory: "Inventory",
    customers: "Customers",
    reviews: "Reviews",
    returns: "Returns",
    exchanges: "Exchanges",
    refunds: "Refunds",
    payments: "Payments",
    transactions: "Transactions",
    newsletter: "Newsletter",
    "activity-log": "Activity log",
    settings: "Settings",
  };
  return titles[segment] ?? "Admin";
}

export function AdminShell({ children }: { children: React.ReactNode }) {
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const sidebar = useRef<HTMLElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const pathname = usePathname() ?? "";
  const params = useParams<{ orderId?: string }>();
  const title = getTitle(pathname, params?.orderId);
  useLockBodyScroll(sidebarOpen);

  useEffect(() => {
    if (!sidebarOpen) return;
    const opener = toggle.current;
    closeButton.current?.focus();
    const desktop = matchMedia("(width >= 48rem)");
    const onResize = () => { if (desktop.matches) setSidebarOpen(false); };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSidebarOpen(false);
      if (event.key !== "Tab") return;
      const items = sidebar.current?.querySelectorAll<HTMLElement>("a[href], button:not([disabled])");
      if (!items?.length) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (event.shiftKey ? document.activeElement === first : document.activeElement === last) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      }
    };
    desktop.addEventListener("change", onResize);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      desktop.removeEventListener("change", onResize);
      document.removeEventListener("keydown", onKeyDown);
      if (opener?.getClientRects().length) opener.focus();
    };
  }, [sidebarOpen]);

  return (
    <div className="flex min-h-dvh bg-[var(--admin-surface)] text-[var(--foreground)]">
      <a
        inert={sidebarOpen}
        href="#admin-main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-md focus:bg-white focus:px-3 focus:py-2 focus:text-sm focus:text-[var(--color-ink)] focus:shadow"
      >
        Skip to main content
      </a>

      {sidebarOpen ? (
        <button
          type="button"
          onClick={() => setSidebarOpen(false)}
          className="fixed inset-0 z-30 bg-black/30 md:hidden"
          aria-label="Close menu"
          tabIndex={-1}
          aria-hidden="true"
        />
      ) : null}

      <aside
        ref={sidebar}
        role={sidebarOpen ? "dialog" : undefined}
        aria-modal={sidebarOpen || undefined}
        aria-label="Admin sidebar"
        className={cn(
          "fixed inset-y-0 left-0 z-40 flex w-[288px] flex-col border-r border-[var(--admin-border-subtle)] bg-[var(--admin-surface)] transition-transform duration-200",
          sidebarOpen ? "translate-x-0" : "invisible -translate-x-full md:visible md:translate-x-0",
          "motion-reduce:transition-none"
        )}
      >
        <div className="flex h-[72px] shrink-0 items-center justify-between border-b border-[var(--admin-border-subtle)] px-5">
          <Link href={ADMIN_BASE} className="flex items-center gap-3">
            <Image
              {...BRAND_LOGO_IMAGE}
              alt="Sudatta's"
              className="h-8 w-auto"
            />
          </Link>
          <Button
            ref={closeButton}
            variant="ghost"
            size="icon"
            onClick={() => setSidebarOpen(false)}
            className="text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)] focus-visible:ring-[var(--color-gold-soft)] md:hidden"
            aria-label="Close menu"
          >
            <X className="h-5 w-5" />
          </Button>
        </div>

        <nav className="min-h-0 flex-1 space-y-1.5 overflow-y-auto overscroll-contain p-4" aria-label="Admin navigation">
          {NAV.map(({ href, icon: Icon, label, match }) => {
            const isActive =
              href === ADMIN_BASE
                ? pathname === ADMIN_BASE || pathname === `${ADMIN_BASE}/`
                : pathname.startsWith(href) || (match ?? []).some((m) => pathname.startsWith(m));

            return (
              <Link
                key={href}
                href={href}
                onClick={() => setSidebarOpen(false)}
                className={cn(
                  "flex items-center gap-3.5 rounded-xl border border-transparent px-4 py-3.5 text-[15px] font-semibold transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-gold-soft)]",
                  isActive
                    ? "bg-[var(--color-gold-soft)] text-[var(--color-green)]"
                    : "text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)]"
                )}
                aria-current={isActive ? "page" : undefined}
              >
                <Icon className="h-5 w-5 shrink-0" />
                {label}
              </Link>
            );
          })}
        </nav>

      </aside>

      <main inert={sidebarOpen} id="admin-main-content" className="flex min-w-0 flex-1 flex-col pt-[72px] md:ml-[288px]">
        <header className="fixed inset-x-0 top-0 z-20 flex h-[72px] items-center gap-3 border-b border-[var(--admin-border-subtle)] bg-[var(--admin-surface)]/95 px-4 backdrop-blur md:left-[288px] md:px-7">
          <Button
            ref={toggle}
            aria-expanded={sidebarOpen}
            variant="ghost"
            size="icon"
            onClick={() => setSidebarOpen(true)}
            className="shrink-0 text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)] focus-visible:ring-[var(--color-gold-soft)] md:hidden"
            aria-label="Open menu"
          >
            <Menu className="h-5 w-5" />
          </Button>
          <div className="min-w-0">
            <p className="text-sm font-medium leading-tight text-[var(--color-gold-soft)]">Sudatta&apos;s Admin</p>
            <h1 className="truncate font-display text-2xl leading-tight text-[var(--color-on-deep)] md:text-[1.7rem]">{title}</h1>
          </div>

          <div className="ml-auto flex shrink-0 items-center gap-1.5">
            <Link
              href={STORE_URL}
              data-button-press
              aria-label="Back to store"
              className="flex items-center gap-2 rounded-xl px-3 py-2 text-sm font-semibold text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)] focus-visible:outline-2 focus-visible:outline-[var(--color-gold-soft)]"
            >
              <ExternalLink className="h-4 w-4" />
              <span className="hidden sm:inline">Back to store</span>
            </Link>
            <button
              type="button"
              aria-label="Sign out"
              onClick={() => signOut({ callbackUrl: "/imtheboss/login" })}
              className="flex items-center gap-2 rounded-xl px-3 py-2 text-sm font-semibold text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)] focus-visible:outline-2 focus-visible:outline-[var(--color-gold-soft)]"
            >
              <LogOut className="h-4 w-4" />
              <span className="hidden sm:inline">Sign out</span>
            </button>
          </div>
        </header>

        <div className="elastic-scroll-content flex-1 p-4 md:p-7 lg:p-8" data-admin-elastic-content>{children}</div>
      </main>
    </div>
  );
}
