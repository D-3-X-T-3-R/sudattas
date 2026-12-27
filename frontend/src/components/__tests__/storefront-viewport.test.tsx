import { act, fireEvent, render, screen } from "@testing-library/react";
import { ProductPurchaseActions } from "@/components/product-purchase-actions";
import { isDesktopViewport } from "@/lib/breakpoints";

it("switches purchase controls and viewport behavior together only at 1024px", () => {
  let width = 360;
  const listeners = new Set<() => void>();
  const original = window.matchMedia;
  const queryMatches = (query: string) => {
    const boundary = query.match(/width\s*(<|>=)\s*([\d.]+)rem/);
    if (!boundary) return false;
    const pixels = Number(boundary[2]) * 16;
    return boundary[1] === "<" ? width < pixels : width >= pixels;
  };
  const media = vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    ...original(query),
    get matches() { return queryMatches(query); },
    addEventListener: (_event, listener) => listeners.add(listener as () => void),
    removeEventListener: (_event, listener) => listeners.delete(listener as () => void),
  }));
  const add = vi.fn();
  try {
    const { container, unmount } = render(
      <ProductPurchaseActions><button onClick={add}>Purchase test item</button></ProductPurchaseActions>,
    );
    for (const next of [360, 640, 768, 853, 1023, 1023.75, 1024, 1065, 1536, 853]) {
      act(() => { width = next; listeners.forEach(listener => listener()); });
      const button = screen.getByRole("button", { name: "Purchase test item" });
      expect(isDesktopViewport()).toBe(next >= 1024);
      expect(container.contains(button)).toBe(next >= 1024);
      if (next < 1024) expect(button.parentElement?.parentElement).toBe(document.body);
      expect(screen.getAllByRole("button", { name: "Purchase test item" })).toHaveLength(1);
      fireEvent.click(button);
    }
    expect(add).toHaveBeenCalledTimes(10);
    unmount();
    expect(listeners.size).toBe(0);
  } finally {
    media.mockRestore();
  }
});
