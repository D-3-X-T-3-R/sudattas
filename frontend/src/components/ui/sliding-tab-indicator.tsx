"use client";

import { useLayoutEffect, useRef, type ReactNode } from "react";
import { cn } from "@/lib/utils";

type Bounds = { x: number; y: number; width: number; height: number };

function tabBounds(tab: HTMLElement): Bounds {
  return { x: tab.offsetLeft, y: tab.offsetTop, width: tab.offsetWidth, height: tab.offsetHeight };
}

export function SlidingTabIndicator({
  activeId,
  getPreviousId,
  className,
  children,
}: {
  activeId: string | undefined;
  getPreviousId?: () => string | undefined;
  className?: string;
  children?: ReactNode;
}) {
  const markerRef = useRef<HTMLSpanElement>(null);
  const destination = useRef<Bounds | null>(null);
  const animation = useRef<Animation | undefined>(undefined);

  useLayoutEffect(() => {
    const marker = markerRef.current;
    const container = marker?.parentElement;
    if (!marker || !container) return;

    const tabs = Array.from(container.querySelectorAll<HTMLElement>(":scope > [data-tab-id]"));
    const selected = tabs.find((tab) => tab.dataset.tabId === activeId);
    if (!selected) {
      animation.current?.cancel();
      destination.current = null;
      return;
    }
    const previousId = getPreviousId?.();
    const previous = tabs.find((tab) => tab.dataset.tabId === previousId);

    function place(animate: boolean) {
      if (!marker || !container || !selected) return;
      const next = tabBounds(selected);
      const last = destination.current;
      if (last && last.x === next.x && last.y === next.y &&
          last.width === next.width && last.height === next.height) return;

      let first = previous ? tabBounds(previous) : null;
      if (last && animate) {
        const from = marker.getBoundingClientRect();
        const origin = container.getBoundingClientRect();
        first = {
          x: from.left - origin.left - container.clientLeft + container.scrollLeft,
          y: from.top - origin.top - container.clientTop + container.scrollTop,
          width: from.width,
          height: from.height,
        };
      }
      animation.current?.cancel();
      destination.current = next;
      marker.style.left = `${next.x}px`;
      marker.style.top = `${next.y}px`;
      marker.style.width = `${next.width}px`;
      marker.style.height = `${next.height}px`;

      if (animate && marker.animate && first?.width && first.height && next.width && next.height &&
          (first.x !== next.x || first.y !== next.y || first.width !== next.width || first.height !== next.height) &&
          !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        animation.current = marker.animate(
          [
            { transform: `translate(${first.x - next.x}px, ${first.y - next.y}px) scale(${first.width / next.width}, ${first.height / next.height})` },
            { transform: "translate(0, 0) scale(1)" },
          ],
          { duration: 260, easing: "cubic-bezier(0.22, 1, 0.36, 1)" }
        );
      }
    }

    place(true);
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => place(false));
    observer.observe(container);
    tabs.forEach((tab) => observer.observe(tab));
    return () => observer.disconnect();
  }, [activeId, getPreviousId]);

  return (
    <span
      ref={markerRef}
      aria-hidden="true"
      hidden={!activeId}
      data-sliding-tab-indicator
      className={cn("pointer-events-none absolute origin-top-left", className)}
    >
      {children}
    </span>
  );
}
