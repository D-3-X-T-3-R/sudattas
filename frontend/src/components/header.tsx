"use client";

import { Fragment, useEffect, useState } from "react";
import { BrandLogo } from "@/components/brand-logo";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Search, Heart, ShoppingBag } from "lucide-react";

import { StorefrontLiveSearch } from "@/components/storefront-live-search";
import { DesktopNavDropdown } from "@/components/desktop-nav-dropdown";
import { cn } from "@/lib/utils";
import { setPendingHomeSection } from "@/hooks/use-scroll-to";
import { useStorefrontSettings } from "@/context/storefront-settings-context";

const NAV_LINKS = [
  { type: "section", id: "top", label: "Home" },
  { type: "section", id: "category-collections", label: "Categories" },
  { type: "section", id: "shop", label: "New Arrivals" },
  { type: "section", id: "collections", label: "Moods" },
  { type: "section", id: "explore", label: "Explore" },
  // { type: "section", id: "journal", label: "Journal" },
  { type: "route", href: "/about", label: "About Us" },
] as const;

const BANNER_SEPARATOR = "                              ★                              ";

export interface HeaderProps {
  query: string;
  setQuery: (q: string) => void;
  cartCount: number;
  wishCount: number;
  setMenuOpen: (open: boolean) => void;
  menuOpen?: boolean;
  menuPresent?: boolean;
  goTo: (id: string, instant?: boolean) => void;
  searchOpen: boolean;
  setSearchOpen: (open: boolean) => void;
  navUseHashLinks?: boolean;
  /** Pages with their own bottom action hide the mobile bar, so the phone header carries search, wishlist and bag. */
  mobileActions?: boolean;
  authEnabled?: boolean;
  authButtons?: React.ReactNode;
}

const ICON_LINKS = {
  wishlist: { href: "/wishlist", label: "Wishlist", Icon: Heart },
  bag: { href: "/bag", label: "Bag", Icon: ShoppingBag },
} as const;

/** Wishlist or bag icon with its item count. Compact keeps the count beside the icon on phones. */
function CountedIconLink({ kind, count, compact = false }: { kind: keyof typeof ICON_LINKS; count: number; compact?: boolean }) {
  const { href, label, Icon } = ICON_LINKS[kind];
  return (
    <Link
      href={href}
      data-button-press
      data-fly-target={kind}
      className={cn(
        "relative inline-flex size-[var(--header-control-size)] shrink-0 items-center justify-center rounded-md text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)]",
        !compact && "border border-transparent hover:border-[var(--color-line)]"
      )}
      aria-label={count > 0 ? `${label}, ${count} ${count === 1 ? "item" : "items"}` : label}
    >
      <Icon className="size-[var(--header-icon-size)]" />
      {count > 0 && (
        <span className={cn(
          "absolute flex h-[var(--utility-badge-size)] min-w-[var(--utility-badge-size)] items-center justify-center rounded-sm bg-[var(--color-gold-on-green)] px-[calc(var(--utility-badge-size)*0.2)] text-[length:var(--utility-badge-font)] font-semibold leading-none text-[var(--color-green)]",
          compact ? "right-0.5 top-0.5" : "right-[calc(var(--utility-badge-size)*-0.2)] top-[calc(var(--utility-badge-size)*-0.2)]"
        )}>
          {count > 99 ? "99+" : count}
        </span>
      )}
    </Link>
  );
}

function AnnouncementBanner() {
  const [paused, setPaused] = useState(false);
  const settings = useStorefrontSettings();
  if (!settings) return null;
  const threshold = settings.freeShippingThresholdMinor;
  const BANNER_TEXT = threshold === 0 ? "FREE SHIPPING ON ALL ORDERS" : `FREE SHIPPING ON ALL ORDERS ABOVE ₹${(threshold / 100).toLocaleString("en-IN")}`;
  const segment = Array(6).fill(`${BANNER_TEXT}${BANNER_SEPARATOR}`).join("");

  return (
    <div
      className="relative flex min-h-[clamp(2.75rem,calc(2.25rem_+_1.25vw),3rem)] items-center overflow-hidden bg-[var(--color-green)] py-[clamp(0.25rem,calc(0.125rem_+_0.5vw),0.5rem)]"
    >
      <span className="sr-only">{BANNER_TEXT}</span>
      <div className="announcement-marquee flex whitespace-nowrap" aria-hidden="true" data-paused={paused}>
        <span className="shrink-0 text-[length:var(--header-banner-font)] leading-normal font-semibold uppercase tracking-[0.22em] text-[var(--color-on-deep)]">
          {segment}
        </span>
        <span className="shrink-0 text-[length:var(--header-banner-font)] leading-normal font-semibold uppercase tracking-[0.22em] text-[var(--color-on-deep)]" aria-hidden>
          {segment}
        </span>
      </div>
      <button type="button" onClick={() => setPaused((value) => !value)}
        className="absolute inset-y-0 right-0 min-h-11 w-[var(--header-control-size)] bg-[var(--color-green)] text-[length:var(--header-banner-font)] text-white motion-reduce:hidden"
        aria-label={paused ? "Resume announcements" : "Pause announcements"}>
        {paused ? "▶" : "Ⅱ"}
      </button>
    </div>
  );
}

export function Header({
  query,
  setQuery,
  cartCount,
  wishCount,
  setMenuOpen,
  menuOpen = false,
  menuPresent = menuOpen,
  goTo,
  searchOpen,
  setSearchOpen,
  navUseHashLinks = false,
  mobileActions = false,
  authEnabled,
  authButtons,
}: HeaderProps) {
  const router = useRouter();
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 14);
    window.addEventListener("scroll", onScroll, { passive: true });
    onScroll();
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  const navigate = (id: string) => {
    if (navUseHashLinks) {
      setPendingHomeSection(id, { fromOtherPage: true });
      router.push("/");
      return;
    }
    goTo(id, false);
  };

  return (
    <header
      data-storefront-header
      className={cn(
        "sticky top-0 z-40 w-full border-b border-[var(--color-green-nav)] bg-[var(--color-green-nav)]",
        menuPresent && "z-[60]",
        scrolled && "shadow-[0_5px_18px_rgba(45,42,38,0.07)]"
      )}
    >
      <AnnouncementBanner />

      {/* Mobile */}
      <div className="pt-[env(safe-area-inset-top)] lg:hidden">
        <div className="relative mx-auto flex h-[calc(var(--header-logo-height)_+_clamp(0.5rem,calc(0.25rem_+_1vw),1rem))] min-h-11 w-full max-w-[var(--container-max)] items-center justify-between px-[var(--header-gutter)]">
          <div className="flex shrink-0 items-center">
            <button
              type="button"
              id="mobile-menu-toggle"
              onClick={() => setMenuOpen(!menuOpen)}
              aria-label={menuOpen ? "Close menu" : "Open menu"}
              aria-expanded={menuOpen}
              className="inline-flex size-[var(--header-control-size)] shrink-0 items-center justify-center text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)]"
            >
              <span aria-hidden="true" className="relative size-[var(--header-icon-size)]">
                <span className={cn("absolute left-0 top-[15%] h-0.5 w-full rounded-full bg-current transition-transform duration-200 motion-reduce:transition-none", menuOpen && "translate-y-[calc(var(--header-icon-size)*0.3)] rotate-45")} />
                <span className={cn("absolute left-0 top-[45%] h-0.5 w-full rounded-full bg-current transition-opacity duration-200 motion-reduce:transition-none", menuOpen && "opacity-0")} />
                <span className={cn("absolute left-0 top-[75%] h-0.5 w-full rounded-full bg-current transition-transform duration-200 motion-reduce:transition-none", menuOpen && "-translate-y-[calc(var(--header-icon-size)*0.3)] -rotate-45")} />
              </span>
            </button>
            {mobileActions ? (
              <button
                type="button"
                onClick={() => setSearchOpen(!searchOpen)}
                data-site-search
                className="inline-flex size-[var(--header-control-size)] shrink-0 items-center justify-center text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)]"
                aria-label="Search"
                aria-expanded={searchOpen}
              >
                <Search className="size-[var(--header-icon-size)]" />
              </button>
            ) : null}
          </div>

          <BrandLogo className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2" />

          {mobileActions ? (
            <div className="flex shrink-0 items-center">
              <CountedIconLink kind="wishlist" count={wishCount} compact />
              <CountedIconLink kind="bag" count={cartCount} compact />
            </div>
          ) : (
            <span className="size-[var(--header-control-size)] shrink-0" aria-hidden />
          )}
        </div>
      </div>

      {/* Desktop: single row */}
      <div className="hidden lg:block">
        <div className="relative mx-auto w-full max-w-[var(--container-max)] px-[var(--header-gutter)]">
          <div className="grid grid-cols-[minmax(0,1fr)_max-content_minmax(max-content,1fr)] items-center gap-[var(--header-group-gap)] py-[var(--header-row-padding)]">
            <nav
              className="relative col-start-2 row-start-1 flex min-w-0 items-center justify-center gap-[var(--header-nav-gap)]"
              aria-label="Primary"
            >
              {NAV_LINKS.map((link) => (
                <Fragment key={link.type === "route" ? link.href : link.id}>
                  {link.type === "section" && link.id === "collections" && (
                    <BrandLogo className="shrink-0" />
                  )}
                {link.type === "route" ? (
                  <Link
                    key={link.href}
                    href={link.href}
                    className="group relative inline-flex min-h-11 min-w-11 items-center justify-center whitespace-nowrap px-[0.125em] py-[0.25em] text-[length:var(--header-nav-font)] font-semibold uppercase tracking-[0.1em] text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)]"
                  >
                    {link.label}
                    <span className="absolute -bottom-1 left-0 h-px w-0 bg-[var(--color-gold)] transition-all group-hover:w-full" />
                  </Link>
                ) : link.id === "category-collections" || link.id === "collections" ? (
                  <DesktopNavDropdown kind={link.id === "category-collections" ? "categories" : "moods"} navigate={navigate} />
                ) : (
                  <button
                    key={link.id}
                    type="button"
                    onClick={() => navigate(link.id)}
                    className="group relative inline-flex min-h-11 min-w-11 items-center justify-center whitespace-nowrap px-[0.125em] py-[0.25em] text-[length:var(--header-nav-font)] font-semibold uppercase tracking-[0.1em] text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)]"
                  >
                    {link.label}
                    <span className="absolute -bottom-1 left-0 h-px w-0 bg-[var(--color-gold)] transition-all group-hover:w-full" />
                  </button>
                )}
                </Fragment>
              ))}
            </nav>

            <div className="col-start-3 row-start-1 flex shrink-0 items-center justify-self-end gap-[var(--header-action-gap)]">
              {authEnabled && authButtons ? (
                <div className="flex items-center">{authButtons}</div>
              ) : null}
              <button
                type="button"
                onClick={() => setSearchOpen(!searchOpen)}
                data-site-search
                className="inline-flex size-[var(--header-control-size)] shrink-0 items-center justify-center rounded-md border border-transparent text-[var(--color-gold-on-green)] transition-colors hover:border-[var(--color-line)] hover:text-[var(--color-gold-soft)]"
                aria-label="Search"
              >
                <Search className="size-[var(--header-icon-size)]" />
              </button>
              <CountedIconLink kind="wishlist" count={wishCount} />
              <CountedIconLink kind="bag" count={cartCount} />
            </div>
          </div>

          {searchOpen ? (
            <div data-site-search className="absolute left-auto right-[var(--header-gutter)] top-full z-50 mt-2 w-[420px] rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-2 shadow-[var(--shadow-soft)]">
              <StorefrontLiveSearch query={query} setQuery={setQuery} onSelect={() => setSearchOpen(false)} />
            </div>
          ) : null}
        </div>
      </div>

      {searchOpen ? (
        <div data-site-search className="fixed left-[var(--gutter-mobile)] right-[var(--gutter-mobile)] top-[var(--site-header-h)] z-50 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-2 shadow-[var(--shadow-soft)] lg:hidden">
          <StorefrontLiveSearch query={query} setQuery={setQuery} onSelect={() => setSearchOpen(false)} />
        </div>
      ) : null}
    </header>
  );
}
