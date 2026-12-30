"use client";

import { useEffect, useRef, useState } from "react";
import { useLockBodyScroll } from "@/hooks/use-lock-body-scroll";
import Link from "next/link";
import Image from "next/image";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { useParams, usePathname } from "next/navigation";
import { signOut } from "next-auth/react";
import { ExternalLink, LogOut, Menu, X } from "lucide-react";
import { AdminActionSlot } from "@/components/admin/admin-section-navigation";
import { Button } from "@/components/ui/button";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { ADMIN_BASE, ADMIN_DOCK, ADMIN_NAV, activeAdminHref, adminPageTitle } from "@/lib/admin-nav-groups";
import { cn } from "@/lib/utils";
import { publicEnv } from "@/lib/env/public";

const STORE_URL = publicEnv.NEXT_PUBLIC_STORE_URL || "/";

const sidebarItemClass =
  "flex min-h-11 w-full items-center gap-3 rounded-full px-4 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-gold-soft)]";
const dockItemClass =
  "relative flex min-h-12 min-w-0 flex-col items-center justify-center gap-0.5 rounded-full text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-[var(--color-green)]";

export function AdminShell({ children }: { children: React.ReactNode }) {
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [actionSlot, setActionSlot] = useState<HTMLDivElement | null>(null);
  const sidebar = useRef<HTMLElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const pathname = usePathname() ?? "";
  const params = useParams<{ orderId?: string }>();
  const title = adminPageTitle(pathname, params?.orderId);
  const activeHref = activeAdminHref(pathname);
  const dockId = ADMIN_DOCK.some(({ href }) => href === activeHref) ? activeHref : "more";
  useLockBodyScroll(sidebarOpen);

  useEffect(() => {
    if (!sidebarOpen) return;
    const opener = toggle.current;
    closeButton.current?.focus();
    const desktop = matchMedia("(width >= 64rem)");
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
          className="fixed inset-0 z-40 bg-black/40 lg:hidden"
          aria-label="Close menu"
          tabIndex={-1}
          aria-hidden="true"
        />
      ) : null}

      <aside
        ref={sidebar}
        role={sidebarOpen ? "dialog" : undefined}
        aria-modal={sidebarOpen || undefined}
        aria-label="Admin menu"
        className={cn(
          "fixed inset-y-0 right-0 z-50 flex w-[min(18rem,85vw)] flex-col bg-[var(--color-green)] pb-[env(safe-area-inset-bottom)] text-[var(--color-on-deep)] transition-transform duration-200 motion-reduce:transition-none lg:left-0 lg:right-auto lg:z-30 lg:w-60",
          sidebarOpen ? "translate-x-0" : "invisible translate-x-full lg:visible lg:translate-x-0"
        )}
      >
        <div className="flex h-16 shrink-0 items-center justify-between pl-6 pr-3">
          <Link href={ADMIN_BASE} onClick={() => setSidebarOpen(false)} className="flex min-h-11 items-center">
            <Image {...BRAND_LOGO_IMAGE} alt="Sudatta's admin" className="h-9 w-auto" />
          </Link>
          <Button
            ref={closeButton}
            variant="ghost"
            size="icon"
            onClick={() => setSidebarOpen(false)}
            className="text-[var(--color-on-deep)] hover:bg-[var(--color-green-2)] focus-visible:ring-[var(--color-gold-soft)] lg:hidden"
            aria-label="Close menu"
          >
            <X />
          </Button>
        </div>

        <nav className="min-h-0 flex-1 space-y-5 overflow-y-auto overscroll-contain px-3 py-2" aria-label="Admin navigation">
          {ADMIN_NAV.map(({ label: group, items }) => (
            <div key={group ?? "home"}>
              {group ? <p className="mb-1 px-4 text-xs font-medium text-[var(--color-on-deep-muted)]">{group}</p> : null}
              <ul className="space-y-1">
                {items.map(({ href, icon: Icon, label }) => {
                  const isActive = href === activeHref;
                  return (
                    <li key={href}>
                      <Link
                        href={href}
                        onClick={() => setSidebarOpen(false)}
                        className={cn(
                          sidebarItemClass,
                          isActive ? "bg-white/15 font-semibold text-[var(--color-gold-soft)]" : "hover:bg-white/5"
                        )}
                        aria-current={isActive ? "page" : undefined}
                      >
                        <Icon className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
                        {label}
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </nav>

        <div className="shrink-0 space-y-1 border-t border-white/15 p-3">
          <Link href={STORE_URL} data-button-press className={cn(sidebarItemClass, "hover:bg-white/5")}>
            <ExternalLink className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
            Back to store
          </Link>
          <button
            type="button"
            onClick={() => signOut({ callbackUrl: "/imtheboss/login" })}
            className={cn(sidebarItemClass, "hover:bg-white/5")}
          >
            <LogOut className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
            Sign out
          </button>
        </div>
      </aside>

      <main inert={sidebarOpen} id="admin-main-content" className="flex min-w-0 flex-1 flex-col lg:ml-60">
        <div className="sticky top-0 z-20 flex h-14 shrink-0 items-center justify-center bg-[var(--color-green)] lg:hidden">
          <Link href={ADMIN_BASE} className="flex min-h-11 items-center">
            <Image {...BRAND_LOGO_IMAGE} alt="Sudatta's admin" className="h-8 w-auto" />
          </Link>
        </div>

        <div
          className="elastic-scroll-content flex-1 px-4 pb-[calc(var(--admin-dock)_+_1.5rem)] pt-5 md:px-6 lg:px-8 lg:pt-8"
          data-admin-elastic-content
        >
          <div className="mx-auto mb-5 flex w-full max-w-[1280px] flex-wrap items-center justify-between gap-x-4 gap-y-3">
            <h1 className="min-w-0 font-display text-[1.75rem] leading-tight text-[var(--color-ink)] lg:text-[2rem]">{title}</h1>
            <div ref={setActionSlot} className="max-w-full empty:hidden" />
          </div>
          <AdminActionSlot.Provider value={actionSlot}>{children}</AdminActionSlot.Provider>
        </div>
      </main>

      <nav
        inert={sidebarOpen}
        aria-label="Admin shortcuts"
        className="fixed inset-x-3 bottom-[calc(0.5rem_+_env(safe-area-inset-bottom))] z-30 mx-auto grid max-w-md grid-cols-5 rounded-full border border-[var(--color-line)] bg-[var(--color-surface)]/98 p-1.5 shadow-[0_10px_30px_rgba(45,42,38,0.18)] backdrop-blur lg:hidden"
      >
        <SlidingTabIndicator activeId={dockId} className="rounded-full bg-[var(--color-green)]/10" />
        {ADMIN_DOCK.map(({ href, icon: Icon, label }) => (
          <Link
            key={href}
            href={href}
            data-tab-id={href}
            data-button-press
            aria-current={href === activeHref ? "page" : undefined}
            className={cn(dockItemClass, href === dockId ? "text-[var(--color-green)]" : "text-[var(--color-ink)]")}
          >
            <Icon className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
            {label}
          </Link>
        ))}
        <button
          ref={toggle}
          type="button"
          data-tab-id="more"
          aria-haspopup="dialog"
          aria-expanded={sidebarOpen}
          onClick={() => setSidebarOpen(true)}
          className={cn(dockItemClass, dockId === "more" ? "text-[var(--color-green)]" : "text-[var(--color-ink)]")}
        >
          <Menu className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
          More
        </button>
      </nav>
    </div>
  );
}
