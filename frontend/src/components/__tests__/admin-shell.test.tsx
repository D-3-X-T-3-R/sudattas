import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AdminShell } from "@/components/admin-shell";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { activeAdminHref, adminPageTitle } from "@/lib/admin-nav-groups";

const route = vi.hoisted(() => ({ pathname: "/imtheboss" }));
vi.mock("next/navigation", () => ({ usePathname: () => route.pathname, useParams: () => ({}) }));
vi.mock("next-auth/react", () => ({ signOut: vi.fn() }));

beforeEach(() => {
  route.pathname = "/imtheboss";
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
});

describe("admin navigation", () => {
  it.each([
    ["/imtheboss", "/imtheboss", "Dashboard"],
    ["/imtheboss/orders/new", "/imtheboss/orders", "Create order"],
    ["/imtheboss/shipments", "/imtheboss/orders", "Shipments"],
    ["/imtheboss/inventory", "/imtheboss/products", "Inventory"],
    ["/imtheboss/refunds", "/imtheboss/payments", "Refunds"],
    ["/imtheboss/activity-log", "/imtheboss/activity-log", "Activity log"],
  ])("highlights the right section on %s", (pathname, href, title) => {
    expect(activeAdminHref(pathname)).toBe(href);
    expect(adminPageTitle(pathname)).toBe(title);
  });

  it("opens the full menu from More and closes it with Escape", () => {
    render(<AdminShell>content</AdminShell>);
    const more = screen.getByRole("button", { name: "More" });
    fireEvent.click(more);
    const menu = screen.getByRole("dialog", { name: "Admin menu" });
    for (const name of ["Customers", "Coupons", "Settings"]) {
      expect(within(menu).getByRole("link", { name })).toBeInTheDocument();
    }
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(more).toHaveAttribute("aria-expanded", "false");
  });

  it("shows one page heading with the page's action beside it", () => {
    route.pathname = "/imtheboss/orders";
    render(<AdminShell><AdminPageShell action={<button>Create order</button>}>rows</AdminPageShell></AdminShell>);
    const heading = screen.getByRole("heading", { level: 1, name: "Orders" });
    expect(within(heading.parentElement!).getByRole("button", { name: "Create order" })).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
  });
});
