import { prefersReducedMotion } from "@/lib/reduced-motion";

type FlyTarget = "bag" | "wishlist";

const DURATION_MS = 780;
const MAX_START_WIDTH = 220;
const LANDING_WIDTH = 26;

/** The header and the mobile bar both have these icons, but only one of each is on screen. */
function visibleIcon(target: FlyTarget) {
  return [...document.querySelectorAll<HTMLElement>(`[data-fly-target="${target}"]`)]
    .find((element) => element.getBoundingClientRect().width > 0);
}

/** The part of the photo the customer can see, or null when it is scrolled mostly out of view. */
function visiblePart(rect: DOMRect) {
  const headerBottom = Math.max(0, document.querySelector("header")?.getBoundingClientRect().bottom ?? 0);
  const top = Math.max(rect.top, headerBottom);
  const bottom = Math.min(rect.bottom, window.innerHeight);
  return rect.width > 0 && bottom - top > rect.height * 0.25 ? { top, bottom } : null;
}

/**
 * Send a small copy of a product photo to the bag or wishlist icon.
 * It replaces the "Added to…" message, which the storefront hooks show only for reduced motion.
 * The count and the spoken announcement also come from those hooks.
 */
export function flyToIcon(target: FlyTarget, photo: Element | null, pressed?: Element | null): void {
  if (prefersReducedMotion()) return;
  const icon = visibleIcon(target);
  const image = photo?.querySelector("img");
  if (!icon?.animate || !photo || !image) return;

  const photoRect = photo.getBoundingClientRect();
  const visible = visiblePart(photoRect);
  const pressedRect = pressed?.getBoundingClientRect();
  if (!visible && !pressedRect?.width) return;
  const width = visible ? Math.min(photoRect.width, MAX_START_WIDTH) : 72;
  const height = photoRect.width ? width * photoRect.height / photoRect.width : width * 1.5;
  const start = visible
    ? { x: photoRect.left + photoRect.width / 2, y: (visible.top + visible.bottom) / 2 }
    : { x: pressedRect!.left + pressedRect!.width / 2, y: pressedRect!.top - height / 2 };
  const iconRect = icon.getBoundingClientRect();
  const x = iconRect.left + iconRect.width / 2 - start.x;
  const y = iconRect.top + iconRect.height / 2 - start.y;

  // Sideways and upward movement are timed differently, which bends the path into an arc.
  const across = document.createElement("div");
  const upward = document.createElement("div");
  const copy = document.createElement("img");
  across.dataset.flyingPhoto = target;
  across.setAttribute("aria-hidden", "true");
  Object.assign(across.style, {
    position: "fixed", zIndex: "70", pointerEvents: "none",
    left: `${start.x - width / 2}px`, top: `${start.y - height / 2}px`, width: `${width}px`, height: `${height}px`,
  });
  Object.assign(upward.style, { width: "100%", height: "100%" });
  copy.src = image.currentSrc || image.src;
  copy.alt = "";
  Object.assign(copy.style, {
    width: "100%", height: "100%", objectFit: "cover",
    borderRadius: "var(--radius-panel)", boxShadow: "var(--shadow-photo)",
  });
  upward.append(copy);
  across.append(upward);
  document.body.append(across);

  const timing = { duration: DURATION_MS, fill: "forwards" as const };
  across.animate([{ transform: "none" }, { transform: `translateX(${x}px)` }], { ...timing, easing: "cubic-bezier(0.6, 0, 0.7, 0.75)" });
  upward.animate([{ transform: "none" }, { transform: `translateY(${y}px)` }], { ...timing, easing: "cubic-bezier(0.45, 0, 0.35, 1)" });
  const flight = copy.animate([
    { transform: "scale(0.96)", opacity: 0 },
    { transform: "scale(1)", opacity: 1, offset: 0.12 },
    { transform: `scale(${LANDING_WIDTH / width})`, opacity: 1, offset: 0.92 },
    { transform: `scale(${LANDING_WIDTH / width * 0.6})`, opacity: 0 },
  ], { ...timing, easing: "ease-in-out" });
  void flight.finished.catch(() => undefined).then(() => {
    across.remove();
    icon.animate([{ scale: "1" }, { scale: "1.25", offset: 0.4 }, { scale: "1" }], { duration: 320, easing: "ease-out" });
  });
}

/** Find a product's photo in a card or bag line by its product id. */
export function productPhoto(productId: string): Element | null {
  return [...document.querySelectorAll("[data-product-photo]")]
    .find((element) => element.getAttribute("data-product-photo") === productId) ?? null;
}
