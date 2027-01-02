"use client";

import { useEffect, useRef } from "react";
import { usePathname, useRouter } from "next/navigation";
import { COMPACT_VIEWPORT } from "@/lib/breakpoints";

type BrowserNavigation = {
  currentEntry?: { index: number };
  entries: () => { url?: string }[];
};

const SITE_HISTORY_KEY = "sudattasSameSiteBack";

function hasSiteHistory() {
  const navigation = (window as Window & { navigation?: BrowserNavigation }).navigation;
  if (navigation?.currentEntry && navigation.currentEntry.index >= 0) {
    const previous = navigation.entries()[navigation.currentEntry.index - 1];
    return !!previous?.url && new URL(previous.url).origin === location.origin;
  }
  return history.state?.[SITE_HISTORY_KEY] === true ||
    (!!document.referrer && new URL(document.referrer).origin === location.origin);
}

function isInteractiveTarget(target: Element) {
  if (target.closest("a, button, input, textarea, select, [contenteditable], [draggable='true'], [data-no-back-swipe]")) return true;
  for (let el: Element | null = target; el && el !== document.body; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true;
  }
  return false;
}

export function EdgeSwipeBack() {
  const router = useRouter();
  const pathname = usePathname();
  const historyLength = useRef(0);

  useEffect(() => {
    const length = history.length;
    if (historyLength.current && length > historyLength.current) {
      history.replaceState({ ...history.state, [SITE_HISTORY_KEY]: true }, "");
    }
    historyLength.current = length;
  }, [pathname]);

  useEffect(() => {
    if (pathname?.startsWith("/imtheboss")) return;
    const mobileTouch = matchMedia(`${COMPACT_VIEWPORT} and (pointer: coarse)`);
    let start: { id: number; x: number; y: number; time: number } | undefined;
    const reset = () => { start = undefined; };
    const onPopState = reset;
    const onStart = (event: TouchEvent) => {
      reset();
      if (!mobileTouch.matches) return;
      if (event.touches.length !== 1 || !hasSiteHistory()) return;
      if (document.querySelector('[role="dialog"][aria-modal="true"], [role="dialog"][data-state="open"]')) return;
      const touch = event.touches[0];
      if (touch.clientX < document.documentElement.clientWidth - 28) return;
      if (!(event.target instanceof Element) || isInteractiveTarget(event.target)) return;
      start = { id: touch.identifier, x: touch.clientX, y: touch.clientY, time: performance.now() };
    };
    const onEnd = (event: TouchEvent) => {
      const gesture = start;
      reset();
      if (!gesture || performance.now() - gesture.time > 600) return;
      const touch = Array.from(event.changedTouches).find((item) => item.identifier === gesture.id);
      if (!touch) return;
      const left = gesture.x - touch.clientX;
      const vertical = Math.abs(gesture.y - touch.clientY);
      if (left >= 80 && vertical <= 45 && left > vertical * 2) router.back();
    };
    document.addEventListener("touchstart", onStart, { passive: true });
    document.addEventListener("touchend", onEnd, { passive: true });
    document.addEventListener("touchcancel", reset);
    window.addEventListener("popstate", onPopState);
    return () => {
      document.removeEventListener("touchstart", onStart);
      document.removeEventListener("touchend", onEnd);
      document.removeEventListener("touchcancel", reset);
      window.removeEventListener("popstate", onPopState);
    };
  }, [router, pathname]);

  return null;
}
