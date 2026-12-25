"use client";

import { useEffect, useRef, useState, type TouchEvent } from "react";

const SETTLE_MS = 220;
type Gesture = { x: number; y: number; width: number; axis: "x" | "y" | null };

export function useGallerySwipe(count: number, selectedIndex: number, onSelect: (index: number) => void) {
  const start = useRef<Gesture | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const offset = useRef(0);
  const dragged = useRef(false);
  const [motion, setMotion] = useState({ index: selectedIndex, count, offset: 0, animated: false, duration: SETTLE_MS });

  useEffect(() => {
    start.current = null;
    offset.current = 0;
    return () => {
      if (timer.current) clearTimeout(timer.current);
      timer.current = null;
      start.current = null;
    };
  }, [count, selectedIndex]);

  function settle(target: number, nextIndex?: number) {
    if (target === 0 && offset.current === 0) return;
    const duration = window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : SETTLE_MS;
    offset.current = target;
    setMotion({ index: selectedIndex, count, offset: target, animated: true, duration });
    timer.current = setTimeout(() => {
      timer.current = null;
      offset.current = 0;
      setMotion({ index: selectedIndex, count, offset: 0, animated: false, duration });
      if (nextIndex !== undefined) onSelect(nextIndex);
    }, duration);
  }

  function cancel() {
    if (timer.current) return;
    start.current = null;
    settle(0);
  }

  const currentMotion = motion.index === selectedIndex && motion.count === count ? motion : { ...motion, offset: 0, animated: false };
  const sign = currentMotion.offset < 0 ? "-" : "+";
  const trackStyle = {
    transform: count > 1 ? `translate3d(calc(-100% ${sign} ${Math.abs(currentMotion.offset)}px), 0, 0)` : "translate3d(0, 0, 0)",
    transition: currentMotion.animated ? `transform ${currentMotion.duration}ms cubic-bezier(0.22, 1, 0.36, 1)` : "none",
    willChange: "transform",
  };

  return {
    trackStyle,
    viewportProps: {
      "data-gallery-swipe": true,
      "data-no-back-swipe": true,
      style: { touchAction: "pan-y pinch-zoom" as const },
      onClickCapture(event: React.MouseEvent<HTMLElement>) {
        if (!dragged.current) return;
        dragged.current = false;
        event.preventDefault();
        event.stopPropagation();
      },
      onTouchStart(event: TouchEvent<HTMLElement>) {
        dragged.current = false;
        if (timer.current) return;
        start.current = null;
        if (count < 2 || event.touches.length > 1) return;
        const touch = event.changedTouches[0];
        if (!touch) return;
        const width = event.currentTarget.clientWidth || event.currentTarget.getBoundingClientRect().width || window.innerWidth;
        start.current = { x: touch.clientX, y: touch.clientY, width, axis: null };
        offset.current = 0;
        setMotion({ index: selectedIndex, count, offset: 0, animated: false, duration: SETTLE_MS });
      },
      onTouchMove(event: TouchEvent<HTMLElement>) {
        if (event.touches.length > 1) { cancel(); return; }
        const origin = start.current;
        const touch = event.changedTouches[0];
        if (!origin || !touch) return;
        const dx = touch.clientX - origin.x;
        const dy = touch.clientY - origin.y;
        if (Math.max(Math.abs(dx), Math.abs(dy)) > 8) dragged.current = true;
        if (!origin.axis && Math.max(Math.abs(dx), Math.abs(dy)) > 6) {
          if (Math.abs(dx) > Math.abs(dy) * 1.25) origin.axis = "x";
          else if (Math.abs(dy) > Math.abs(dx) * 1.25) origin.axis = "y";
        }
        if (origin.axis !== "x") return;
        offset.current = Math.max(-origin.width, Math.min(dx, origin.width));
        setMotion({ index: selectedIndex, count, offset: offset.current, animated: false, duration: SETTLE_MS });
      },
      onTouchCancel: cancel,
      onTouchEnd(event: TouchEvent<HTMLElement>) {
        if (timer.current) return;
        const origin = start.current;
        start.current = null;
        const touch = event.changedTouches[0];
        if (!origin || !touch || count < 2 || event.touches.length > 0) { settle(0); return; }
        const dx = touch.clientX - origin.x;
        const dy = touch.clientY - origin.y;
        if (origin.axis === "y" || Math.abs(dx) < 40 || Math.abs(dx) <= Math.abs(dy) * 1.25) { settle(0); return; }
        const direction = dx < 0 ? 1 : -1;
        settle(-direction * origin.width, (selectedIndex + direction + count) % count);
      },
    },
  };
}
