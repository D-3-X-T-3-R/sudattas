import { render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import Layout from "@/app/imtheboss/layout";
import Loading from "@/app/imtheboss/loading";

const route = vi.hoisted(() => ({ pathname: "/imtheboss/orders" }));
vi.mock("next/navigation", () => ({ usePathname: () => route.pathname }));
vi.mock("@/components/admin-shell", () => ({ AdminShell: ({ children }: { children: ReactNode }) => <div>{children}</div> }));

it.each([
  ["/imtheboss/orders", "/imtheboss/shipments", "Orders", "Shipments"],
  ["/imtheboss/products", "/imtheboss/inventory", "Products", "Inventory"],
  ["/imtheboss/payments", "/imtheboss/refunds", "Payments", "Refunds"],
])("keeps section navigation mounted while %s changes to %s", (from, to, fromLabel, toLabel) => {
  route.pathname = from;
  const { rerender } = render(<Layout><div>Loaded content</div></Layout>);
  const previousTab = screen.getByRole("tab", { name: fromLabel });
  route.pathname = to;
  rerender(<Layout><Loading /></Layout>);
  expect(screen.getByRole("tab", { name: fromLabel })).toBe(previousTab);
  expect(screen.getByRole("tab", { name: toLabel })).toHaveAttribute("aria-selected", "true");
  expect(screen.getByRole("status", { name: "Loading section" })).toBeInTheDocument();
  expect(screen.queryByText("Loaded content")).not.toBeInTheDocument();
});
