/**
 * Storefront modes mirror Tailwind's lg breakpoint. Width alone selects the mode.
 * Use base/max-lg utilities for compact layouts and lg utilities for desktop.
 * Size continuously with clamp()/container units; avoid extra viewport modes.
 */
export const COMPACT_VIEWPORT = "(width < 64rem)";
export const DESKTOP_VIEWPORT = "(width >= 64rem)";

export function isDesktopViewport(): boolean {
  return typeof window !== "undefined" && window.matchMedia(DESKTOP_VIEWPORT).matches;
}
