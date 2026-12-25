import { render, screen } from "@testing-library/react";
import { MobileBottomBar } from "@/components/mobile-bottom-bar";

const route = vi.hoisted(() => ({ pathname: "/product/kurta" }));
vi.mock("next/navigation", () => ({ usePathname: () => route.pathname }));

it("hides floating navigation on the PDP and restores it after leaving", () => {
  const props = { wishCount: 0, cartCount: 0, authenticated: false, onProfileOpen: vi.fn(), onSearchOpen: vi.fn() };
  const { rerender } = render(<MobileBottomBar {...props} />);
  expect(screen.queryByRole("navigation", { name: "Mobile utilities" })).not.toBeInTheDocument();
  route.pathname = "/";
  rerender(<MobileBottomBar {...props} />);
  expect(screen.getByRole("navigation", { name: "Mobile utilities" })).toBeInTheDocument();
});
