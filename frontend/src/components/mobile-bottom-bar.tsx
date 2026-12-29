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
  const current = pathname === "/" || pathname === "/wishlist" ||
    pathname === "/bag" || (authenticated && pathname === "/profile") ? pathname : undefined;
  const itemClass =
    "relative flex h-[var(--utility-control-size)] min-h-11 min-w-11 items-center justify-center rounded-full px-[var(--utility-gap)] text-[var(--color-ink)] transition-colors hover:bg-[var(--color-surface-soft)] hover:text-[var(--color-green)] aria-[current=page]:hover:bg-transparent aria-expanded:hover:bg-transparent";
  const iconWrapClass =
    "relative inline-flex size-[calc(var(--utility-icon-size)_+_0.25rem)] items-center justify-center";
  const iconClass = "size-[var(--utility-icon-size)] shrink-0";
  const badgeClass = "absolute right-[calc(var(--utility-badge-size)*-0.3)] top-[calc(var(--utility-badge-size)*-0.3)] flex h-[var(--utility-badge-size)] min-w-[var(--utility-badge-size)] items-center justify-center rounded-sm bg-[var(--color-gold-on-green)] px-[calc(var(--utility-badge-size)*0.2)] font-sans text-[length:var(--utility-badge-font)] font-semibold leading-none text-[var(--color-green)]";

  return (
    <nav
      className="mobile-bottom-bar fixed z-40 mx-auto w-[80%] min-w-[min(16rem,calc(100%_-_1.5rem))] max-w-[28rem] rounded-full border border-[var(--color-line)] bg-[var(--color-surface)]/98 shadow-[0_10px_30px_rgba(45,42,38,0.18)] backdrop-blur will-change-transform [backface-visibility:hidden] [transform:translateZ(0)] lg:hidden"
      style={{
        bottom: "calc(var(--utility-dock-bottom) + env(safe-area-inset-bottom))",
        left: "max(0.75rem, env(safe-area-inset-left))",
        right: "max(0.75rem, env(safe-area-inset-right))",
      }}
      aria-label="Mobile utilities"
    >
      <div className="relative mx-auto grid w-full grid-cols-5 gap-[var(--utility-gap)] px-[var(--utility-dock-padding)] py-[var(--utility-dock-padding)]">
        <SlidingTabIndicator
          activeId={searchOpen ? "search" : current}
          className="rounded-full bg-[var(--color-green)]/10"
        />
        <Link href="/" className={itemClass} aria-label="Home" aria-current={current === "/" ? "page" : undefined} data-tab-id="/" data-button-press>
          <span className={iconWrapClass}>
            <Home className={iconClass} />
          </span>
        </Link>

        {authenticated ? (
          <Link href="/profile" className={itemClass} aria-label="Profile" aria-current={current === "/profile" ? "page" : undefined} data-tab-id="/profile" data-button-press>
            <span className={iconWrapClass}>
              <User className={iconClass} />
            </span>
          </Link>
        ) : (
          <button type="button" onClick={onProfileOpen} className={itemClass} aria-label="Sign in">
            <span className={iconWrapClass}>
              <User className={iconClass} />
            </span>
          </button>
        )}

        <button data-site-search data-tab-id="search" type="button" onClick={onSearchOpen} className={itemClass} aria-label="Search" aria-expanded={searchOpen}>
          <span className={iconWrapClass}>
            <Search className={iconClass} />
          </span>
        </button>

        <Link
          href="/wishlist"
          data-button-press
          data-tab-id="/wishlist"
          data-fly-target="wishlist"
          className={cn(itemClass, wishCount > 0 && "text-[var(--color-gold-text)]")}
          aria-label={wishCount > 0 ? `Wishlist, ${wishCount} ${wishCount === 1 ? "item" : "items"}` : "Wishlist"}
          aria-current={current === "/wishlist" ? "page" : undefined}
        >
          <span className={iconWrapClass}>
            <Heart className={iconClass} />
            {wishCount > 0 && (
              <span className={badgeClass}>
                {wishCount}
              </span>
            )}
          </span>
        </Link>

        <Link
          href="/bag"
          data-button-press
          data-tab-id="/bag"
          data-fly-target="bag"
          className={cn(itemClass, cartCount > 0 && "text-[var(--color-gold-text)]")}
          aria-label={cartCount > 0 ? `Bag, ${cartCount} ${cartCount === 1 ? "item" : "items"}` : "Bag"}
          aria-current={current === "/bag" ? "page" : undefined}
        >
          <span className={iconWrapClass}>
            <ShoppingBag className={iconClass} />
            {cartCount > 0 && (
              <span className={badgeClass}>
                {cartCount}
              </span>
            )}
          </span>
        </Link>
      </div>
    </nav>
  );
}
