"use client";

import { Children, useRef } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

export interface ScrollCarouselProps {
  children: React.ReactNode;
  className?: string;
  itemClassName?: string;
}

export function ScrollCarousel({ children, className, itemClassName }: ScrollCarouselProps) {
  const trackRef = useRef<HTMLDivElement>(null);

  const scrollByPage = (direction: 1 | -1) => {
    const node = trackRef.current;
    if (!node) return;
    node.scrollBy({ left: direction * node.clientWidth * 0.85, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth" });
  };

  return (
    <div className={cn(className)}>
      <div
        ref={trackRef}
        className="flex snap-x snap-mandatory gap-4 overflow-x-auto scroll-smooth motion-reduce:scroll-auto pb-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        {Children.map(children, (child) => (
          <div className={cn("w-[68%] shrink-0 snap-start lg:w-[24%]", itemClassName)}>
            {child}
          </div>
        ))}
      </div>

      <div className="mt-4 hidden justify-end gap-2 lg:flex">
        <Button
          type="button"
          onClick={() => scrollByPage(-1)}
          aria-label="Scroll to previous items"
          variant="outline" size="icon"
        >
          <ChevronLeft className="h-4 w-4" />
        </Button>
        <Button
          type="button"
          onClick={() => scrollByPage(1)}
          aria-label="Scroll to next items"
          variant="outline" size="icon"
        >
          <ChevronRight className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
}
