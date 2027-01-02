import { render, screen } from "@testing-library/react";
import { popWishlistHeart, WishlistHeart } from "@/components/ui/wishlist-heart";

const animate = vi.fn();
function setup(reduced = false) {
  vi.stubGlobal("matchMedia", () => ({ matches: reduced }));
  HTMLElement.prototype.animate = animate as never;
  const view = render(<button><WishlistHeart wished={false} /></button>);
  return { ...view, button: screen.getByRole("button") };
}
beforeEach(() => animate.mockReset());
afterEach(() => {
  vi.unstubAllGlobals();
  delete (HTMLElement.prototype as Partial<HTMLElement>).animate;
});

it("pops the heart, fills it and sends out a ring", () => {
  const { button } = setup();
  popWishlistHeart(button);
  expect(animate).toHaveBeenCalledTimes(3);
});

it("stays still for reduced motion", () => {
  popWishlistHeart(setup(true).button);
  expect(animate).not.toHaveBeenCalled();
});

it("shows the fill only when saved, without animating saved hearts as the page loads", () => {
  const { button, rerender } = setup();
  const fill = button.querySelector("[data-heart-fill]");
  expect(fill).toHaveClass("opacity-0");
  rerender(<button><WishlistHeart wished /></button>);
  expect(fill).toHaveClass("opacity-100");
  expect(animate).not.toHaveBeenCalled();
});
