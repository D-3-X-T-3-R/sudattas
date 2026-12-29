"use client";

import { useEffect } from "react";

const PRESS_TARGETS = 'button, input:is([type="button"], [type="submit"], [type="reset"], [type="image"]), [role="button"], [data-button-press]';

export function ButtonPressFeedback() {
  useEffect(() => {
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const animations = new WeakMap<HTMLElement, Animation>();

    function animatePress(event: MouseEvent) {
      if (reducedMotion.matches || !(event.target instanceof Element)) return;
      const button = event.target.closest<HTMLElement>(PRESS_TARGETS);
      // Large surfaces such as product photos opt out: shrinking them exposes the card behind.
      if (!button?.animate || button.closest(':disabled, [aria-disabled="true"], [data-no-button-press]')) return;

      animations.get(button)?.cancel();
      const animation = button.animate(
        [
          { scale: "1" },
          { scale: "0.96", offset: 0.32, easing: "cubic-bezier(0.2, 0.65, 0.35, 1)" },
          { scale: "1" },
        ],
        { duration: 190, composite: "add" }
      );
      animations.set(button, animation);
      animation.onfinish = () => {
        if (animations.get(button) === animation) animations.delete(button);
      };
    }

    function onPointerDown(event: PointerEvent) {
      if (event.isPrimary && event.button === 0) animatePress(event);
    }
    function onClick(event: MouseEvent) {
      if (event.detail === 0) animatePress(event);
    }
    document.addEventListener("pointerdown", onPointerDown, { capture: true, passive: true });
    document.addEventListener("click", onClick, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("click", onClick, true);
    };
  }, []);

  return null;
}
