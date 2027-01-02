import { Heart } from "lucide-react";
import { prefersReducedMotion } from "@/lib/reduced-motion";
import { cn } from "@/lib/utils";

const DURATION_MS = 420;
// Inline because Button sizes every icon inside it to 16px.
const FILL_BOX = { width: "100%", height: "100%" };

/** Fill the heart from its centre, pop it and send out one gold ring. Call it when saving. */
export function popWishlistHeart(button: Element): void {
  if (prefersReducedMotion()) return;
  const heart = button.querySelector<HTMLElement>("[data-heart]");
  const fill = button.querySelector<HTMLElement>("[data-heart-fill]");
  const ring = button.querySelector<HTMLElement>("[data-heart-ring]");
  if (!heart?.animate || !fill || !ring) return;
  heart.animate(
    [
      { transform: "scale(1)" },
      { transform: "scale(0.8)", offset: 0.2 },
      { transform: "scale(1.2)", offset: 0.6 },
      { transform: "scale(1)" },
    ],
    { duration: DURATION_MS, easing: "ease-out" }
  );
  fill.animate(
    [
      { clipPath: "circle(0% at 50% 50%)" },
      { clipPath: "circle(0% at 50% 50%)", offset: 0.15 },
      { clipPath: "circle(75% at 50% 50%)", offset: 0.6 },
      { clipPath: "circle(75% at 50% 50%)" },
    ],
    { duration: DURATION_MS }
  );
  ring.animate(
    [
      { transform: "scale(0.6)", opacity: 0 },
      { transform: "scale(0.9)", opacity: 1, offset: 0.35 },
      { transform: "scale(1.8)", opacity: 0 },
    ],
    { duration: DURATION_MS, easing: "ease-out" }
  );
}

/**
 * Charcoal outline when unsaved, filled red when saved. Removing only fades the fill.
 * On photos the heart gets a pale centre and edge instead of a box, so it shows on any picture.
 */
export function WishlistHeart({ wished, onPhoto = false }: { wished: boolean; onPhoto?: boolean }) {
  return (
    <span className={cn("relative block shrink-0", onPhoto ? "h-6 w-6" : "h-7 w-7")} aria-hidden="true">
      <span data-heart-ring className="pointer-events-none absolute inset-0 rounded-full border border-[var(--color-gold)] opacity-0" />
      <span data-heart className={cn("absolute inset-0", onPhoto && "[filter:drop-shadow(0_0_1px_var(--color-surface))_drop-shadow(0_0_2px_var(--color-surface))]")}>
        <Heart className={cn("absolute inset-0", onPhoto && "fill-[var(--color-surface)]/80")} style={FILL_BOX} />
        <span
          data-heart-fill
          className={cn(
            "absolute inset-0 text-[var(--color-heart)] motion-reduce:transition-none",
            wished ? "opacity-100" : "opacity-0 transition-opacity duration-150"
          )}
        >
          <Heart className="fill-current" style={FILL_BOX} />
        </span>
      </span>
    </span>
  );
}
