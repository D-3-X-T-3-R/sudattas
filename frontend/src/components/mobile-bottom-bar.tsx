"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { Heart, Home, Search, ShoppingBag, User } from "lucide-react";
import { cn } from "@/lib/utils";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";

export interface MobileBottomBarProps {
  wishCount: number;
  cartCount: number;
  authenticated: boolean;
  searchOpen?: boolean;
  onProfileOpen: () => void;
  onSearchOpen: () => void;
}

export function MobileBottomBar({
  wishCount,
  cartCount,
  authenticated,
  searchOpen = false,
  onProfileOpen,
  onSearchOpen,
}: MobileBottomBarProps) {
  const pathname = usePathname();
  if (pathname?.startsWith("/product/")) return null;
  const current = pathname === "/" || pathname === "/wishlist" ||
    pathname === "/bag" || (authenticated && pathname === "/profile") ? pathname : undefined;
  const itemClass =
    "relative flex min-h-12 min-w-0 items-center justify-center rounded-full px-1 text-[var(--color-ink)] transition-colors hover:bg-[var(--color-surface-soft)] hover:text-[var(--color-green)] aria-[current=page]:hover:bg-transparent aria-expanded:hover:bg-transparent";
  const iconWrapClass =
    "relative inline-flex h-6 w-6 items-center justify-center";

  return (
    <nav
      className="mobile-bottom-bar fixed z-40 mx-auto w-[80%] max-w-sm rounded-full border border-[var(--color-line)] bg-[var(--color-surface)]/98 shadow-[0_10px_30px_rgba(45,42,38,0.18)] backdrop-blur will-change-transform [backface-visibility:hidden] [transform:translateZ(0)] lg:hidden"
      style={{
        bottom: "calc(0.75rem + env(safe-area-inset-bottom))",
        left: "max(0.75rem, env(safe-area-inset-left))",
        right: "max(0.75rem, env(safe-area-inset-right))",
      }}
      aria-label="Mobile utilities"
    >
      <div className="relative mx-auto grid w-full grid-cols-5 gap-1 px-2 py-1.5">
        <SlidingTabIndicator
          activeId={searchOpen ? "search" : current}
          className="rounded-full bg-[var(--color-green)]/10"
        />
        <Link href="/" className={itemClass} aria-label="Home" aria-current={current === "/" ? "page" : undefined} data-tab-id="/" data-button-press>
          <span className={iconWrapClass}>
            <Home className="h-5 w-5" />
          </span>
        </Link>

        {authenticated ? (
          <Link href="/profile" className={itemClass} aria-label="Profile" aria-current={current === "/profile" ? "page" : undefined} data-tab-id="/profile" data-button-press>
            <span className={iconWrapClass}>
              <User className="h-5 w-5" />
            </span>
          </Link>
        ) : (
          <button type="button" onClick={onProfileOpen} className={itemClass} aria-label="Sign in">
            <span className={iconWrapClass}>
              <User className="h-5 w-5" />
            </span>
          </button>
        )}

        <button data-site-search data-tab-id="search" type="button" onClick={onSearchOpen} className={itemClass} aria-label="Search" aria-expanded={searchOpen}>
          <span className={iconWrapClass}>
            <Search className="h-5 w-5" />
          </span>
        </button>

        <Link
          href="/wishlist"
          data-button-press
          data-tab-id="/wishlist"
          className={cn(itemClass, wishCount > 0 && "text-[var(--color-gold)]")}
          aria-label="Wishlist"
          aria-current={current === "/wishlist" ? "page" : undefined}
        >
          <span className={iconWrapClass}>
            <Heart className="h-5 w-5" />
            {wishCount > 0 && (
              <span className="absolute -right-2 -top-2 flex h-5 min-w-5 items-center justify-center rounded-sm bg-[var(--color-gold)] px-1 font-sans text-[10px] font-semibold text-white">
                {wishCount}
              </span>
            )}
          </span>
        </Link>

        <Link
          href="/bag"
          data-button-press
          data-tab-id="/bag"
          className={cn(itemClass, cartCount > 0 && "text-[var(--color-gold)]")}
          aria-label="Bag"
          aria-current={current === "/bag" ? "page" : undefined}
        >
          <span className={iconWrapClass}>
            <ShoppingBag className="h-5 w-5" />
            {cartCount > 0 && (
              <span className="absolute -right-2 -top-2 flex h-5 min-w-5 items-center justify-center rounded-sm bg-[var(--color-gold)] px-1 font-sans text-[10px] font-semibold text-white">
                {cartCount}
              </span>
            )}
          </span>
        </Link>
      </div>
    </nav>
  );
}
