"use client";

import { useState, type CSSProperties } from "react";
import Image from "next/image";
import { useGallerySwipe } from "@/hooks/use-gallery-swipe";
import { bypassProductImageOptimization } from "@/lib/product-image-policy";
import { cn } from "@/lib/utils";

/** Used until a photo has loaded and its real shape is known. */
const DEFAULT_RATIO = 2 / 3;
const SETTLE_MS = 320;
const measureStep = (viewport: HTMLElement) => viewport.querySelector<HTMLElement>("[data-gallery-track]")?.offsetWidth ?? 0;

/**
 * Product page photos. Compact screens show a soft coverflow, with the neighbouring photos
 * tilted beside the current one; desktop shows one framed photo. The geometry is in globals.css.
 */
export function ProductCoverflow({ images, productName, selectedIndex, onSelect, onOpen }: {
  images: string[];
  productName: string;
  selectedIndex: number;
  onSelect: (index: number) => void;
  onOpen: () => void;
}) {
  const [ratios, setRatios] = useState<Record<string, number>>({});
  const count = images.length;
  const current = Math.max(0, Math.min(selectedIndex, count - 1));
  // Each photo keeps its own element while it moves, so nothing reloads when a swipe ends.
  const [place, setPlace] = useState({ position: 0, index: current });
  if (place.index !== current) setPlace({ position: place.position + current - place.index, index: current });
  const select = (index: number, direction: 1 | -1) => {
    setPlace({ position: place.position + direction, index });
    onSelect(index);
  };
  const swipe = useGallerySwipe(count, current, select, { measureStep, settleMs: SETTLE_MS });
  const slots = count > 1 ? [-2, -1, 0, 1, 2] : count ? [0] : [];
  const widest = Math.max(DEFAULT_RATIO, ...images.map((src) => ratios[src] ?? 0));
  const dragging = !swipe.animated && swipe.progress !== 0;

  return (
    <div {...swipe.viewportProps} role="group" aria-label="Product photos"
      data-dragging={dragging || undefined} data-settling={swipe.animated || undefined}
      style={{ ...swipe.viewportProps.style, "--widest-ratio": widest, "--settle": `${SETTLE_MS}ms` } as CSSProperties}
      className="pdp-coverflow relative select-none lg:aspect-[2/3] lg:rounded-[var(--radius-md)] lg:border lg:border-[var(--color-line)] lg:bg-[var(--color-surface-soft)] lg:shadow-[var(--shadow-soft)]">
      {count === 1 && images[0] ? <div aria-hidden="true" className="absolute inset-0 overflow-hidden lg:hidden">
        <Image src={images[0]} alt="" width={800} height={1200} sizes="80vw" draggable={false}
          unoptimized={bypassProductImageOptimization(images[0])} className="h-full w-full scale-110 object-cover opacity-50 blur-2xl" />
      </div> : null}
      <div data-gallery-track className="pdp-coverflow-track">
        {slots.map((slot) => {
          const index = (((current + slot) % count) + count) % count;
          const src = images[index];
          const active = slot === 0;
          const cardPosition = place.position + slot;
          const position = slot + swipe.progress;
          const tilt = Math.max(-1, Math.min(position, 1));
          return (
            <div key={cardPosition} id={active ? "pdp-main-image" : undefined} data-slot-offset={slot} aria-hidden={!active}
              onClick={active ? undefined : () => swipe.go(slot < 0 ? -1 : 1)}
              className={cn(
                "pdp-coverflow-slide overflow-hidden max-lg:rounded-[var(--radius-panel)] max-lg:shadow-[var(--shadow-photo)]",
                !active && "[&>button]:pointer-events-none"
              )}
              style={{
                "--position": position,
                // Outer photos tuck in behind the side ones, so no gap opens as they arrive.
                "--spread": tilt + (position - tilt) * 0.75,
                "--tilt": tilt,
                "--depth": Math.abs(tilt),
                "--visible": Math.max(0, Math.min(1, 2 - Math.abs(position))),
                "--ratio": ratios[src] ?? DEFAULT_RATIO,
                zIndex: 10 - Math.round(Math.abs(position) * 4),
              } as CSSProperties}>
              <button type="button" data-no-button-press tabIndex={active ? 0 : -1} aria-label={`Enlarge photo ${index + 1} of ${productName}`} onClick={onOpen}
                className="relative block h-full w-full cursor-zoom-in [-webkit-tap-highlight-color:transparent] focus-visible:outline-2 focus-visible:-outline-offset-4 focus-visible:outline-[var(--color-green)]">
                <Image src={src} alt={productName} width={800} height={1200} priority={cardPosition === 0} loading="eager" fetchPriority={cardPosition === 0 ? "high" : "low"} draggable={false}
                  onLoad={({ currentTarget: { naturalWidth, naturalHeight } }) => {
                    if (naturalWidth && naturalHeight) setRatios((previous) => previous[src] ? previous : { ...previous, [src]: naturalWidth / naturalHeight });
                  }}
                  className="absolute inset-0 h-full w-full object-cover" sizes="(width < 64rem) 80vw, 50vw" unoptimized={bypassProductImageOptimization(src)} />
              </button>
              <span aria-hidden="true"
                className={cn(
                  "pdp-coverflow-shade pointer-events-none absolute inset-0 from-[var(--color-photo-shade)] to-transparent lg:hidden",
                  position < 0 ? "bg-linear-to-l" : "bg-linear-to-r"
                )} />
            </div>
          );
        })}
      </div>
    </div>
  );
}
