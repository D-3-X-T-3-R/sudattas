"use client";

import { useEffect } from "react";

const PRESS_TARGETS = 'button, input:is([type="button"], [type="submit"], [type="reset"], [type="image"]), [role="button"], [data-button-press]';

export function ButtonPressFeedback() {
  useEffect(() => {
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const animations = new WeakMap<HTMLElement, Animation>();

    function onClick(event: MouseEvent) {
      if (reducedMotion.matches || !(event.target instanceof Element)) return;
      const button = event.target.closest<HTMLElement>(PRESS_TARGETS);
      if (!button?.animate || button.closest(':disabled, [aria-disabled="true"]')) return;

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

    // Capture clicks from native controls and portalled dialogs, including keyboard activation.
    document.addEventListener("click", onClick, true);
    return () => document.removeEventListener("click", onClick, true);
  }, []);

  return null;
}
