/** Fired when the saved bag changed outside the bag itself, e.g. an order was placed or cancelled. */
export const CART_CHANGED_EVENT = "sudattas-cart-changed";

export function notifyCartChanged(): void {
  if (typeof window !== "undefined") window.dispatchEvent(new Event(CART_CHANGED_EVENT));
}
