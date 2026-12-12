"use client";

import { useEffect } from "react";
import { usePathname } from "next/navigation";

const MOBILE_MOTION = "(max-width: 1023px) and (prefers-reduced-motion: no-preference)";
const OFFSET = "--elastic-offset";
type Edge = "top" | "bottom";

type Gesture = {
  id: number;
  x: number;
  y: number;
  previousY: number;
  sampleTime: number;
  velocity: number;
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

export function MobileElasticOverscroll() {
  const pathname = usePathname();

  useEffect(() => {
    const media = matchMedia(MOBILE_MOTION);
    let gesture: Gesture | undefined;
    let content: HTMLElement | null = null;
    let wheelDistance = 0;
    let wheelTimer: ReturnType<typeof setTimeout> | undefined;
    let flingFrame = 0;
    let flingAnimation: Animation | undefined;

    const finish = () => {
      gesture = undefined;
      clearTimeout(wheelTimer);
      wheelTimer = undefined;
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
      finish();
      cancelFling();
    };

    const getContent = (target: EventTarget | null) => {
      if (!media.matches || !(target instanceof Element)) return null;
      if (document.querySelector('[role="dialog"][data-state="open"], [role="dialog"][aria-modal="true"]') ||
          getComputedStyle(document.body).overflowY === "hidden" || ownsVerticalScroll(target)) return null;
      return document.querySelector<HTMLElement>("[data-admin-elastic-content]") ??
        document.querySelector<HTMLElement>("[data-storefront-elastic-content]");
    };

    const applyPull = (target: HTMLElement, distance: number) => {
      target.setAttribute("data-elastic-pulling", "");
      const offset = Math.sign(distance) * 72 * (1 - Math.exp(-Math.abs(distance) / 105));
      target.style.setProperty(OFFSET, `${offset.toFixed(2)}px`);
    };

    const start = (event: TouchEvent) => {
      reset();
      if (event.touches.length !== 1) return;
      content = getContent(event.target);
      if (!content) return;
      const touch = event.touches[0];
      gesture = {
        id: touch.identifier, x: touch.clientX, y: touch.clientY, previousY: touch.clientY,
        sampleTime: event.timeStamp, velocity: 0,
      };
    };

    const move = (event: TouchEvent) => {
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

      if (!gesture.edge) {
        const vertical = Math.abs(y - gesture.y);
        const horizontal = Math.abs(x - gesture.x);
        if (horizontal > 8 && horizontal > vertical) { finish(); return; }
        if (vertical < 6) return;
        const edge = outwardEdge(dy);
        if (!edge) return;
        gesture.edge = edge;
        gesture.anchor = previousY;
      }

      const raw = y - (gesture.anchor ?? y);
      const distance = gesture.edge === "top" ? Math.max(raw, 0) : Math.min(raw, 0);
      if (distance === 0) { finish(); return; }
      if (event.cancelable) event.preventDefault();
      applyPull(content, distance);
    };

    const end = (event: TouchEvent) => {
      const released = gesture;
      const target = content;
      const offsetAtRelease = parseFloat(target?.style.getPropertyValue(OFFSET) ?? "");
      finish();
      if (!released || !target || event.touches.length !== 0) return;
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
      if (gesture || event.ctrlKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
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

    document.addEventListener("touchstart", start, { passive: true });
    document.addEventListener("touchmove", move, { passive: false });
    document.addEventListener("touchend", end, { passive: true });
    document.addEventListener("touchcancel", reset, { passive: true });
    document.addEventListener("wheel", wheel, { passive: false });
    media.addEventListener("change", reset);
    return () => {
      reset();
      document.removeEventListener("touchstart", start);
      document.removeEventListener("touchmove", move);
      document.removeEventListener("touchend", end);
      document.removeEventListener("touchcancel", reset);
      document.removeEventListener("wheel", wheel);
      media.removeEventListener("change", reset);
    };
  }, [pathname]);

  return null;
}
