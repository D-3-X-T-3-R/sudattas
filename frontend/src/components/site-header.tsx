"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useReducedMotion } from "framer-motion";
import { User } from "lucide-react";
import { useSession } from "next-auth/react";
import { Header } from "@/components/header";
import { MenuDrawer } from "@/components/menu-drawer";
import { MobileBottomBar } from "@/components/mobile-bottom-bar";
import { useStorefront } from "@/context/storefront-context";
import { useStorefrontLogin } from "@/context/storefront-login-context";
import { useLockBodyScroll } from "@/hooks/use-lock-body-scroll";
import { useHeaderHeight } from "@/hooks/use-header-height";
import { DESKTOP_VIEWPORT } from "@/lib/breakpoints";
import { goTo } from "@/hooks/use-scroll-to";

/** Global storefront header. Admin routes opt out in this component. */
export function SiteHeader() {
  const pathname = usePathname() ?? "";
  const { cartCount, wishCount } = useStorefront();
  const { status, data: session } = useSession();
  const { openLogin } = useStorefrontLogin();
  const [query, setQuery] = useState("");
  const [menuOpen, setMenuOpen] = useState(false);
  const closeMenu = useCallback(() => setMenuOpen(false), []);
  const [menuPresent, setMenuPresent] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const reduceMotion = !!useReducedMotion();
  useLockBodyScroll(menuPresent);
  useHeaderHeight(!pathname.startsWith("/imtheboss"));

  useEffect(() => {
    const desktop = matchMedia(DESKTOP_VIEWPORT);
    const closeOnDesktop = () => {
      if (!desktop.matches) return;
      setMenuOpen(false);
      setSearchOpen(false);
    };
    desktop.addEventListener("change", closeOnDesktop);
    return () => desktop.removeEventListener("change", closeOnDesktop);
  }, []);

  useEffect(() => {
    if (!searchOpen) return;
    const dismissOutsideSearch = (event: MouseEvent) => {
      if (event.target instanceof Element && !event.target.closest("[data-site-search]")) {
        setSearchOpen(false);
      }
    };
    const dismissOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSearchOpen(false);
    };
    document.addEventListener("click", dismissOutsideSearch);
    document.addEventListener("keydown", dismissOnEscape);
    return () => {
      document.removeEventListener("click", dismissOutsideSearch);
      document.removeEventListener("keydown", dismissOnEscape);
    };
  }, [searchOpen]);

  useEffect(() => {
    const className = "storefront-mobile-utilities";
    if (pathname.startsWith("/imtheboss")) {
      document.documentElement.classList.remove(className);
      return;
    }

    document.documentElement.classList.add(className);
    document.documentElement.classList.toggle("storefront-product-page", pathname.startsWith("/product/"));
    return () => document.documentElement.classList.remove(className, "storefront-product-page");
  }, [pathname]);

  const firstName = useMemo(() => {
    const rawName = session?.user?.name?.trim() ?? "";
    const looksLikePhone = /^\+?\d{10,15}$/.test(rawName);
    return !rawName || looksLikePhone ? "Profile" : rawName.split(/\s+/)[0];
  }, [session?.user?.name]);

  if (pathname.startsWith("/imtheboss")) return null;

  return (
    <>
      <Header
        query={query}
        setQuery={setQuery}
        cartCount={cartCount}
        wishCount={wishCount}
        setMenuOpen={(open) => {
          if (open) setMenuPresent(true);
          setMenuOpen(open);
        }}
        menuOpen={menuOpen}
        menuPresent={menuPresent}
        goTo={(id, instant) => goTo(id, instant ?? reduceMotion)}
        searchOpen={searchOpen}
        setSearchOpen={setSearchOpen}
        navUseHashLinks={pathname !== "/"}
        authEnabled
        authButtons={
          status === "authenticated" ? (
            <Link
              href="/profile"
              data-button-press
              className="inline-flex h-[var(--header-control-size)] min-h-11 shrink-0 items-center gap-[var(--utility-gap)] whitespace-nowrap rounded-md border border-[var(--color-gold)]/40 bg-transparent px-[var(--header-auth-padding)] text-[length:var(--header-auth-font)] font-semibold uppercase tracking-[0.14em] text-[var(--color-gold-on-green)] transition-colors hover:border-[var(--color-gold)] hover:text-[var(--color-gold-soft)]"
              aria-label="Open profile"
            >
              <User className="size-[var(--header-icon-size)] shrink-0" />
              <span className="max-w-[var(--header-profile-width)] truncate">{firstName}</span>
            </Link>
          ) : (
            <button
              type="button"
              onClick={() => openLogin(pathname || "/")}
              className="inline-flex h-[var(--header-control-size)] min-h-11 shrink-0 items-center gap-[var(--utility-gap)] whitespace-nowrap rounded-md border border-[var(--color-gold)]/40 bg-transparent px-[var(--header-auth-padding)] text-[length:var(--header-auth-font)] font-semibold uppercase tracking-[0.14em] text-[var(--color-gold-on-green)] transition-colors hover:border-[var(--color-gold)] hover:text-[var(--color-gold-soft)]"
              aria-label="Sign in"
            >
              <User className="size-[var(--header-icon-size)] shrink-0" />
              Sign In
            </button>
          )
        }
      />
      <MenuDrawer
        open={menuOpen}
        onClose={closeMenu}
        onExitComplete={() => { if (!menuOpen) setMenuPresent(false); }}
        reduceMotion={reduceMotion}
      />
      <MobileBottomBar
        wishCount={wishCount}
        cartCount={cartCount}
        authenticated={status === "authenticated"}
        searchOpen={searchOpen}
        onProfileOpen={() => openLogin(pathname || "/")}
        onSearchOpen={() => setSearchOpen((open) => !open)}
      />
    </>
  );
}
