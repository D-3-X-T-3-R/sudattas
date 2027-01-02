"use client";

import { useSyncExternalStore, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { COMPACT_VIEWPORT } from "@/lib/breakpoints";

function subscribe(onChange: () => void) {
  const media = window.matchMedia(COMPACT_VIEWPORT);
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
}

const isMobile = () => window.matchMedia(COMPACT_VIEWPORT).matches;
const serverSnapshot = () => false;

export function ProductPurchaseActions({ children }: { children: ReactNode }) {
  const mobile = useSyncExternalStore(subscribe, isMobile, serverSnapshot);
  const actions = (
    <div className="product-purchase-actions product-page-purchase-actions pt-6"
      style={{ display: "grid", gridTemplateColumns: "2.75rem minmax(0, 1fr)", alignItems: "stretch", width: "100%", gap: "0.5rem" }}>
      {children}
    </div>
  );

  // Keep the fixed mobile bar outside animated page containers and their stacking contexts.
  return mobile ? createPortal(actions, document.body) : actions;
}
