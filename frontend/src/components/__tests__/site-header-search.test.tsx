import { fireEvent, render, screen } from "@testing-library/react";
import { SiteHeader } from "@/components/site-header";
const state = vi.hoisted(() => ({ pathname: "/", cartCount: 0, cartLoading: false }));
afterEach(() => { Object.assign(state, { pathname: "/", cartCount: 0, cartLoading: false }); });
vi.mock("next/navigation", () => ({ usePathname: () => state.pathname }));
vi.mock("next-auth/react", () => ({ useSession: () => ({ status: "unauthenticated", data: null }) }));
vi.mock("framer-motion", () => ({ useReducedMotion: () => true }));
vi.mock("@/context/storefront-context", () => ({ useStorefront: () => ({ cartCount: state.cartCount, cartLoading: state.cartLoading, wishCount: 0 }) }));
vi.mock("@/context/storefront-login-context", () => ({ useStorefrontLogin: () => ({ openLogin: vi.fn() }) }));
vi.mock("@/hooks/use-lock-body-scroll", () => ({ useLockBodyScroll: vi.fn() }));
vi.mock("@/components/menu-drawer", () => ({ MenuDrawer: ({ onExitComplete }: { onExitComplete: () => void }) => <button onClick={onExitComplete}>Finish drawer exit</button> }));
vi.mock("@/components/header", () => ({
  Header: ({ searchOpen, setMenuOpen, menuOpen, menuPresent, mobileActions }: { mobileActions: boolean; searchOpen: boolean; setMenuOpen: (open: boolean) => void; menuOpen: boolean; menuPresent: boolean }) => <header data-testid="header" data-menu-present={menuPresent} data-mobile-actions={mobileActions}>
    <button onClick={() => setMenuOpen(!menuOpen)}>{menuOpen ? "Close menu" : "Open menu"}</button>
    {searchOpen && <div data-site-search><input aria-label="Search products" /></div>}
  </header>,
}));

it("keeps search open inside its panel and dismisses it for another navigation action", () => {
  render(<SiteHeader />);
  fireEvent.click(screen.getByRole("button", { name: "Search" }));
  const input = screen.getByRole("textbox", { name: "Search products" });
  fireEvent.click(input);
  fireEvent.change(input, { target: { value: "silk" } });
  expect(input).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Sign in" }));
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Search" }));
  fireEvent.click(screen.getByRole("button", { name: "Open menu" }));
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
});

it("allows toggling search and dismissing with Escape", () => {
  render(<SiteHeader />);
  const search = screen.getByRole("button", { name: "Search" });
  fireEvent.click(search);
  expect(screen.getByRole("textbox")).toBeInTheDocument();
  fireEvent.click(search);
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  fireEvent.click(search);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
});

it("keeps the toggle above the drawer until its exit animation completes", () => {
  render(<SiteHeader />);
  fireEvent.click(screen.getByRole("button", { name: "Open menu" }));
  expect(screen.getByTestId("header")).toHaveAttribute("data-menu-present", "true");
  fireEvent.click(screen.getByRole("button", { name: "Close menu" }));
  expect(screen.getByRole("button", { name: "Open menu" })).toBeInTheDocument();
  expect(screen.getByTestId("header")).toHaveAttribute("data-menu-present", "true");
  fireEvent.click(screen.getByRole("button", { name: "Finish drawer exit" }));
  expect(screen.getByTestId("header")).toHaveAttribute("data-menu-present", "false");
});

it.each([
  ["home page", { pathname: "/", cartCount: 2 }, true],
  ["product page", { pathname: "/product/kurta" }, false],
  ["bag with items", { pathname: "/bag", cartCount: 2 }, false],
  ["bag while loading", { pathname: "/bag", cartLoading: true }, false],
  ["empty bag", { pathname: "/bag" }, true],
])("shows either the mobile bar or the header icons: %s", (_name, page, barShown) => {
  Object.assign(state, page);
  render(<SiteHeader />);
  expect(screen.queryAllByRole("navigation", { name: "Mobile utilities" })).toHaveLength(barShown ? 1 : 0);
  expect(screen.getByTestId("header")).toHaveAttribute("data-mobile-actions", String(!barShown));
});

it("brings the mobile bar back when the bag is emptied", () => {
  Object.assign(state, { pathname: "/bag", cartCount: 1 });
  const { rerender } = render(<SiteHeader />);
  expect(document.documentElement).toHaveClass("storefront-bag-checkout");
  state.cartCount = 0;
  rerender(<SiteHeader />);
  expect(screen.getByRole("navigation", { name: "Mobile utilities" })).toBeInTheDocument();
  expect(document.documentElement).not.toHaveClass("storefront-bag-checkout");
});
