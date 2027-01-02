"use client";

import type { ReactNode } from "react";
import { useGallerySwipe } from "@/hooks/use-gallery-swipe";
import { cn } from "@/lib/utils";

interface SwipePhotoGalleryProps {
  images: string[];
  selectedIndex: number;
  onSelect: (index: number) => void;
  className?: string;
  id?: string;
  renderImage: (src: string, active: boolean, index: number) => ReactNode;
  children?: ReactNode;
}

export function SwipePhotoGallery({ images, selectedIndex, onSelect, className, id, renderImage, children }: SwipePhotoGalleryProps) {
  const current = Math.max(0, Math.min(selectedIndex, images.length - 1));
  const swipe = useGallerySwipe(images.length, current, onSelect);
  const slides = images.length > 1
    ? [(current - 1 + images.length) % images.length, current, (current + 1) % images.length]
    : images.length ? [current] : [];

  return (
    <div id={id} {...swipe.viewportProps} role="group" aria-label="Product photos"
      className={cn("relative select-none overflow-hidden", className)}>
      {slides.length > 0 && <div data-gallery-track className="absolute inset-0 flex h-full w-full" style={swipe.trackStyle}>
        {slides.map((index, slot) => {
          const active = images.length === 1 || slot === 1;
          return <div key={slot} aria-hidden={!active} className="relative h-full w-full shrink-0">
            {renderImage(images[index], active, index)}
          </div>;
        })}
      </div>}
      {children}
    </div>
  );
}
