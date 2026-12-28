"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { cn } from "@/lib/utils";

const EDGE_TOLERANCE = 1;

/** Match the header's lg desktop switch; compact layouts stay consistent across phones and foldables. */
export function ResponsiveCardRow({
  children,
  className,
  itemCount,
  label,
  reduceMotion = false,
  mobileGrid = false,
}: {
  children: ReactNode;
  className?: string;
  itemCount: number;
  label: string;
  reduceMotion?: boolean;
  mobileGrid?: boolean;
}) {
  const rowRef = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(0);
  const [offsets, setOffsets] = useState<number[]>([]);
  const [atStart, setAtStart] = useState(true);
  const [atEnd, setAtEnd] = useState(true);
  const hasDesktopArrows = itemCount > 3;

  useEffect(() => {
    const row = rowRef.current;
    if (!row) return;
    let positions: number[] = [];
    const updateActive = () => {
      const maxScroll = Math.max(0, row.scrollWidth - row.clientWidth);
      const left = row.scrollLeft;
      setAtStart(left <= EDGE_TOLERANCE);
      setAtEnd(maxScroll - left <= EDGE_TOLERANCE);
      setActive(positions.reduce((nearest, offset, index) =>
        Math.abs(offset - left) < Math.abs(positions[nearest] - left) ? index : nearest, 0));
    };
    const update = () => {
      const maxScroll = Math.max(0, row.scrollWidth - row.clientWidth);
      const cards = Array.from(row.children).filter((child) => child.getClientRects().length > 0);
      const first = cards[0]?.getBoundingClientRect().left ?? 0;
      const next = [...new Set(cards.map((child) =>
        Math.round(Math.max(0, Math.min(maxScroll, child.getBoundingClientRect().left - first)))))];
      positions = next;
      setOffsets((previous) => previous.join(",") === next.join(",") ? previous : next);
      updateActive();
    };
    update();
    row.addEventListener("scroll", updateActive, { passive: true });
    const observer = new ResizeObserver(update);
    observer.observe(row);
    return () => {
      row.removeEventListener("scroll", updateActive);
      observer.disconnect();
    };
  }, [itemCount]);

  const scrollTo = (left: number | undefined) => {
    if (left === undefined) return;
    rowRef.current?.scrollTo({
      left,
      behavior: reduceMotion || matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
    });
  };
  const scrollByCard = (direction: "previous" | "next") => {
    const row = rowRef.current;
    if (!row) return;
    const left = row.scrollLeft;
    if (direction === "next") {
      scrollTo(offsets.find((offset) => offset > left + EDGE_TOLERANCE) ?? row.scrollWidth - row.clientWidth);
    } else {
      scrollTo(offsets.reduce((previous, offset) => offset < left - EDGE_TOLERANCE ? offset : previous, 0));
    }
  };
  const arrowClass = "hidden h-11 w-11 items-center justify-center rounded-full border border-[var(--color-gold)] bg-[var(--color-surface)] text-[var(--color-green)] transition-colors hover:bg-[var(--color-green)] hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--color-green)] disabled:opacity-35 disabled:hover:bg-[var(--color-surface)] disabled:hover:text-[var(--color-green)] lg:inline-flex";

  return (
    <div className={cn("mx-auto mt-4", className)}>
      <div className={cn(hasDesktopArrows && "lg:grid lg:grid-cols-[auto_minmax(0,1fr)_auto] lg:items-center lg:gap-3")}>
        {hasDesktopArrows && (
          <button type="button" className={arrowClass} aria-label={`Previous ${label.toLowerCase()}`}
            disabled={atStart} onClick={() => scrollByCard("previous")}>
            <ChevronLeft className="size-5" aria-hidden="true" />
          </button>
        )}
        <div
          ref={rowRef}
          role="group"
          aria-label={label}
          className={cn(
            "min-w-0 overscroll-x-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden [&>*]:min-w-0 [&>*]:snap-start lg:grid lg:auto-cols-[calc((100%-2.5rem)/3)] lg:gap-5 lg:snap-x lg:snap-mandatory lg:grid-flow-col lg:grid-cols-none lg:grid-rows-1 lg:overflow-x-auto lg:overflow-y-hidden lg:pb-3",
            mobileGrid ? "grid grid-cols-2 gap-4" : "flex snap-x snap-mandatory gap-3 overflow-x-auto pb-3 [&>*]:shrink-0 [&>*]:basis-[calc((100%-0.75rem)/2)] lg:[&>*]:basis-auto",
          )}
        >
          {children}
        </div>
        {hasDesktopArrows && (
          <button type="button" className={arrowClass} aria-label={`Next ${label.toLowerCase()}`}
            disabled={atEnd} onClick={() => scrollByCard("next")}>
            <ChevronRight className="size-5" aria-hidden="true" />
          </button>
        )}
      </div>
      {!mobileGrid && offsets.length > 1 && (
        <nav aria-label={`${label} carousel navigation`} className="flex flex-wrap justify-center lg:hidden">
          {offsets.map((offset, index) => (
            <button
              key={index}
              type="button"
              aria-label={`Scroll ${label.toLowerCase()} to position ${index + 1}`}
              aria-current={active === index ? "true" : undefined}
              className="flex h-11 w-11 items-center justify-center rounded-full"
              onClick={() => scrollTo(offset)}
            >
              <span className={cn("h-1.5 w-1.5 rounded-full", active === index ? "bg-black" : "bg-[#9CA0A5]")} />
            </button>
          ))}
        </nav>
      )}
    </div>
  );
}
