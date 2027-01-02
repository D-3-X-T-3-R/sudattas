import { act, fireEvent, render, screen } from "@testing-library/react";
import { ProductPurchaseActions } from "@/components/product-purchase-actions";

it("keeps mobile purchase controls outside the page and returns them inline on desktop", () => {
  let mobile = true;
  const listeners = new Set<() => void>();
  const media = {
    get matches() { return mobile; },
    addEventListener: (_event: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_event: string, listener: () => void) => listeners.delete(listener),
  };
  const matchMedia = vi.spyOn(window, "matchMedia").mockReturnValue(media as unknown as MediaQueryList);
  const addToBag = vi.fn();
  const wish = vi.fn();
  const controls = (quantity: number) => (
    <ProductPurchaseActions>
      <button onClick={() => addToBag(quantity)}>Add to bag</button>
      <button onClick={wish}>Wishlist</button>
    </ProductPurchaseActions>
  );
  try {
    const { container, rerender, unmount } = render(controls(1));
    const bar = screen.getByRole("button", { name: "Add to bag" }).parentElement!;
    expect(bar.parentElement).toBe(document.body);
    expect(container).not.toContainElement(bar);
    rerender(controls(2));
    fireEvent.click(screen.getByRole("button", { name: "Add to bag" }));
    fireEvent.click(screen.getByRole("button", { name: "Wishlist" }));
    expect(addToBag).toHaveBeenCalledWith(2);
    expect(wish).toHaveBeenCalledOnce();
    act(() => {
      mobile = false;
      listeners.forEach((listener) => listener());
    });
    expect(container).toContainElement(screen.getByRole("button", { name: "Add to bag" }));
    expect(screen.getAllByRole("button", { name: "Add to bag" })).toHaveLength(1);
    unmount();
    expect(listeners.size).toBe(0);
  } finally {
    matchMedia.mockRestore();
  }
});
