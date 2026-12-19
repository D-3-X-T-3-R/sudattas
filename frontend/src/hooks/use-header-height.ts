"use client";

import { useEffect } from "react";

export function useHeaderHeight(enabled: boolean): void {
  useEffect(() => {
    if (!enabled) return;
    const header = document.querySelector("[data-storefront-header]");
    if (!header) return;
    const root = document.documentElement;
    const update = () => root.style.setProperty("--site-header-h", `${header.getBoundingClientRect().height}px`);
    const observer = new ResizeObserver(update);
    update();
    observer.observe(header);
    return () => {
      observer.disconnect();
      root.style.removeProperty("--site-header-h");
    };
  }, [enabled]);
}