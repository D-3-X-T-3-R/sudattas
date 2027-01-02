"use client";

import { useEffect, useState } from "react";
import { usePathname } from "next/navigation";
import { COMPACT_VIEWPORT } from "@/lib/breakpoints";

const MOBILE_LAYOUT = COMPACT_VIEWPORT;
const MOBILE_MOTION = `${MOBILE_LAYOUT} and (prefers-reduced-motion: no-preference)`;
const REFRESH_THRESHOLD = 115;
const REFRESH_FEEDBACK_MS = 300;
const OFFSET = "--elastic-offset";
type Edge = "top" | "bottom";
type RefreshNotice = { top: number; rotation: number; refreshing: boolean };

type Gesture = {
  id: number;
  x: number;
  y: number;
  previousY: number;
  sampleTime: number;
  velocity: number;
  refreshTop?: number;
  edge?: Edge;
  anchor?: number;
};

function ownsVerticalScroll(target: Element) {
  if (target.closest("input, textarea, select, [contenteditable], [draggable='true'], [data-no-elastic-scroll]")) return true;
  for (let el: Element | null = target; el && el !== document.body; el = el.parentElement) {
    if (el.scrollHeight > el.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(el).overflowY)) return true;
  }
  return false;
}

function outwardEdge(delta: number): Edge | undefined {
  const scroll = document.scrollingElement;
  if (!scroll) return;
  const scrollRange = scroll.scrollHeight - scroll.clientHeight;
  if (scrollRange <= 2) return;
  if (delta > 0 && scroll.scrollTop <= 2) return "top";
  if (delta < 0 && scrollRange - scroll.scrollTop <= 2) return "bottom";
}

function applyPull(target: HTMLElement, distance: number) {
  target.setAttribute("data-elastic-pulling", "");
  const offset = Math.sign(distance) * 72 * (1 - Math.exp(-Math.abs(distance) / 105));
  target.style.setProperty(OFFSET, `${offset.toFixed(2)}px`);
}

export function MobileElasticOverscroll() {
  const pathname = usePathname();
  const [refreshNotice, setRefreshNotice] = useState<RefreshNotice | null>(null);

  useEffect(() => {
    const media = matchMedia(MOBILE_MOTION);
    const mobile = matchMedia(MOBILE_LAYOUT);
    const storefront = !pathname?.startsWith("/imtheboss");
    let gesture: Gesture | undefined;
    let content: HTMLElement | null = null;
    let wheelDistance = 0;
    let wheelTimer: ReturnType<typeof setTimeout> | undefined;
    let reloadTimer: ReturnType<typeof setTimeout> | undefined;
    let flingFrame = 0;
    let flingAnimation: Animation | undefined;

    const finish = () => {
      document.removeEventListener("touchmove", move, true);
      gesture = undefined;
      clearTimeout(wheelTimer);
      wheelTimer = undefined;
      setRefreshNotice(null);
      wheelDistance = 0;
      content?.removeAttribute("data-elastic-pulling");
      content?.style.removeProperty(OFFSET);
      content = null;
    };

    const cancelFling = () => {
      cancelAnimationFrame(flingFrame);
      flingAnimation?.cancel();
      flingAnimation = undefined;
    };

    const reset = () => {
      clearTimeout(reloadTimer);
      reloadTimer = undefined;
      finish();
      cancelFling();
    };

    const getContent = (target: EventTarget | null) => {
      if (!(target instanceof Element)) return null;
      if (document.querySelector('[role="dialog"][data-state="open"], [role="dialog"][aria-modal="true"]') ||
          getComputedStyle(document.body).overflowY === "hidden" || ownsVerticalScroll(target)) return null;
      return document.querySelector<HTMLElement>("[data-admin-elastic-content]") ??
        document.querySelector<HTMLElement>("[data-storefront-elastic-content]");
    };

    const start = (event: TouchEvent) => {
      if (reloadTimer !== undefined) return;
      reset();
      if ((!media.matches && !(storefront && mobile.matches)) || event.touches.length !== 1) return;
      if (!outwardEdge(1) && !outwardEdge(-1)) return;
      content = getContent(event.target);
      if (!content) return;
      const touch = event.touches[0];
      const target = event.target;
      const canRefresh = storefront && mobile.matches && window.scrollY <= 2 &&
        content.hasAttribute("data-storefront-elastic-content") && target instanceof Element &&
        (content.contains(target) || Boolean(target.closest("[data-storefront-header]")));
      gesture = {
        id: touch.identifier, x: touch.clientX, y: touch.clientY, previousY: touch.clientY,
        sampleTime: event.timeStamp, velocity: 0,
        refreshTop: canRefresh ? Math.max(0, content.getBoundingClientRect().top) + 8 : undefined,
      };
      document.addEventListener("touchmove", move, { capture: true, passive: false });
    };

    const move = (event: TouchEvent) => {
      if (reloadTimer !== undefined) {
        if (event.cancelable) event.preventDefault();
        return;
      }
      if (!gesture || !content) return;
      if (event.touches.length !== 1) { finish(); return; }
      const touch = event.touches[0];
      if (touch.identifier !== gesture.id) return;
      const { clientX: x, clientY: y } = touch;
      const dy = y - gesture.previousY;
      const previousY = gesture.previousY;
      gesture.previousY = y;
      const elapsed = Math.max(8, event.timeStamp - gesture.sampleTime);
      gesture.sampleTime = event.timeStamp;
      gesture.velocity = dy / elapsed;

      const pull = y - gesture.y;
      if (!gesture.edge) {
        const vertical = Math.abs(pull);
        const horizontal = Math.abs(x - gesture.x);
        if (horizontal > 8 && horizontal > vertical) { finish(); return; }
        const pullingFromTop = gesture.refreshTop !== undefined && pull > horizontal;
        if (vertical < 6) {
          const onControl = event.target instanceof Element && event.target.closest("a, button");
          if (pullingFromTop && !onControl && event.cancelable) event.preventDefault();
          return;
        }
        if (pull < 0) gesture.refreshTop = undefined;
        const edge = pullingFromTop ? "top" : media.matches ? outwardEdge(dy) : undefined;
        if (!edge) return;
        gesture.edge = edge;
        gesture.anchor = pullingFromTop ? gesture.y : previousY;
      }

      const raw = y - (gesture.anchor ?? y);
      const distance = gesture.edge === "top" ? Math.max(raw, 0) : Math.min(raw, 0);
      if (distance === 0) { finish(); return; }
      if (event.cancelable) event.preventDefault();
      if (media.matches) applyPull(content, distance);
      if (gesture.edge === "top" && gesture.refreshTop !== undefined && pull > 0) {
        setRefreshNotice({
          top: gesture.refreshTop,
          rotation: Math.min(pull / REFRESH_THRESHOLD, 1) * 360,
          refreshing: false,
        });
      }
    };

    const end = (event: TouchEvent) => {
      if (reloadTimer !== undefined) return;
      const released = gesture;
      const target = content;
      const offsetAtRelease = parseFloat(target?.style.getPropertyValue(OFFSET) ?? "");
      finish();
      if (!released || !target || event.touches.length !== 0) return;
      const touch = Array.from(event.changedTouches).find((item) => item.identifier === released.id);
      if (released.refreshTop !== undefined && released.edge === "top" && touch &&
          touch.clientY - released.y >= REFRESH_THRESHOLD &&
          !/^\/(bag|checkout|profile)(\/|$)/.test(pathname ?? "")) {
        setRefreshNotice({ top: released.refreshTop, rotation: 360, refreshing: true });
        reloadTimer = setTimeout(() => window.location.reload(), REFRESH_FEEDBACK_MS);
        return;
      }
      if (!media.matches) return;
      if (released.edge && Number.isFinite(offsetAtRelease)) {
        // Start the return from the actual pull distance even if release arrived
        // before the browser painted the final touchmove.
        flingAnimation = target.animate(
          [{ top: `${offsetAtRelease}px` }, { top: "0px" }],
          { duration: 360, easing: "cubic-bezier(0.22, 1.18, 0.36, 1)" },
        );
        return;
      }
      const { velocity, sampleTime, previousY, y } = released;
      if (event.timeStamp - sampleTime > 90 || Math.abs(velocity) < 0.25 || Math.abs(previousY - y) < 22) return;

      // Native flick scrolling can hit the page boundary after the finger lifts.
      // Wait briefly for that boundary and animate only if momentum reaches it.
      const deadline = performance.now() + 450;
      const watchEdge = () => {
        if (!media.matches || !target.isConnected || performance.now() > deadline) return;
        if (!outwardEdge(velocity)) {
          flingFrame = requestAnimationFrame(watchEdge);
          return;
        }
        const offset = Math.sign(velocity) * Math.min(46, 15 + Math.abs(velocity) * 12);
        flingAnimation = target.animate(
          [{ top: "0px" }, { top: `${offset}px`, offset: 0.24 }, { top: "0px" }],
          { duration: 390, easing: "cubic-bezier(0.2, 0.75, 0.3, 1)" },
        );
      };
      flingFrame = requestAnimationFrame(watchEdge);
    };

    // Keep the mobile layout usable with a wheel or trackpad, including in responsive previews.
    const wheel = (event: WheelEvent) => {
      if (!coarse.matches || !media.matches || reloadTimer !== undefined || gesture || event.ctrlKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
      const target = getContent(event.target);
      if (!target || !outwardEdge(-event.deltaY)) {
        if (wheelTimer !== undefined) finish();
        return;
      }
      if (event.cancelable) event.preventDefault();
      content = target;
      const pixels = event.deltaMode === 1 ? event.deltaY * 16 :
        event.deltaMode === 2 ? event.deltaY * window.innerHeight : event.deltaY;
      if (Math.sign(wheelDistance) === Math.sign(pixels)) wheelDistance = 0;
      wheelDistance = Math.max(-175, Math.min(175, wheelDistance - pixels * 0.45));
      applyPull(target, wheelDistance);
      clearTimeout(wheelTimer);
      wheelTimer = setTimeout(finish, 120);
    };

    document.addEventListener("touchstart", start, { capture: true, passive: true });
    document.addEventListener("touchend", end, { passive: true });
    document.addEventListener("touchcancel", reset, { passive: true });
    const coarse = matchMedia("(pointer: coarse)");
    const syncWheel = () => {
      document.removeEventListener("wheel", wheel);
      if (media.matches && coarse.matches) document.addEventListener("wheel", wheel, { passive: false });
    };
    syncWheel();
    coarse.addEventListener("change", syncWheel);
    media.addEventListener("change", syncWheel);
    media.addEventListener("change", reset);
    mobile.addEventListener("change", reset);
    return () => {
      clearTimeout(reloadTimer);
      reloadTimer = undefined;
      reset();
      document.removeEventListener("touchstart", start, true);
      document.removeEventListener("touchmove", move, true);
      document.removeEventListener("touchend", end);
      document.removeEventListener("touchcancel", reset);
      document.removeEventListener("wheel", wheel);
      coarse.removeEventListener("change", syncWheel);
      media.removeEventListener("change", syncWheel);
      media.removeEventListener("change", reset);
      mobile.removeEventListener("change", reset);
    };
  }, [pathname]);

  return refreshNotice ? <RefreshStatus {...refreshNotice} /> : null;
}

function RefreshStatus({ top, rotation, refreshing }: RefreshNotice) {
  return (
    <div
      role="status"
      aria-label={refreshing ? "Refreshing page" : "Pull to refresh"}
      className="pointer-events-none fixed left-1/2 z-30 -translate-x-1/2 rounded-full border border-[var(--color-line)] bg-[var(--color-surface)] p-2 text-[var(--color-green)] shadow-[var(--shadow-subtle)]"
      style={{ top }}
    >
      <svg
        aria-hidden="true"
        width="20"
        height="20"
        viewBox="0 0 24 24"
        className="motion-safe:animate-spin"
        style={{ display: "block", color: "var(--color-green, #184A39)" }}
      >
        <path
          d="M12 3a9 9 0 1 1-9 9"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.5"
          strokeLinecap="round"
          transform={`rotate(${rotation} 12 12)`}
        />
      </svg>
    </div>
  );
}
