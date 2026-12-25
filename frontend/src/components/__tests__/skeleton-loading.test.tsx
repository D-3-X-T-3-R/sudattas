import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CardsSkeleton, ChartSkeleton, DonutSkeleton, FormSkeleton, RowsSkeleton, StatsSkeleton } from "@/components/ui/skeleton";
import { OrdersTableCard } from "@/domains/admin/orders/components/orders-table-card";
import { StorefrontLiveSearch } from "@/components/storefront-live-search";
import { AdminNumber } from "@/components/admin/admin-number";

const query = vi.hoisted(() => ({ isPending: true, isError: false, data: [] as unknown[] }));
vi.mock("@tanstack/react-query", () => ({ useQuery: () => query }));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push: vi.fn() }) }));

afterEach(() => { cleanup(); query.isPending = true; query.isError = false; query.data = []; });

describe("shared loading skeletons", () => {
  it.each([CardsSkeleton, RowsSkeleton, FormSkeleton, ChartSkeleton, DonutSkeleton, StatsSkeleton])("announces one loading region with noninteractive decorative shapes (%s)", (Component) => {
    const { container } = render(<Component />);
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(container.querySelector("button, input, a, [tabindex]")).toBeNull();
    const shapes = container.querySelectorAll("span[aria-hidden=true]");
    expect(shapes.length).toBeGreaterThan(0);
    shapes.forEach(shape => expect(shape.className).toContain("motion-safe:animate-pulse"));
  });

  it("replaces pending admin counts without presenting a false zero", () => {
    const { rerender } = render(<AdminNumber value={0} pending />);
    expect(screen.getByRole("status", { name: "Loading value" })).toBeInTheDocument();
    expect(screen.queryByText("0")).not.toBeInTheDocument();
    rerender(<AdminNumber value={0} />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getByText("0")).toBeInTheDocument();
  });

  it("replaces admin table placeholders with empty and error states when requests finish", () => {
    const props = { isLoading: true, isError: false, orders: [], statuses: [], page: 1, pageSize: 20, setPage: vi.fn() };
    const { rerender } = render(<OrdersTableCard {...props} />);
    expect(screen.getByRole("status", { name: "Loading orders" })).toBeInTheDocument();
    expect(screen.queryByText("No orders in this range.")).not.toBeInTheDocument();
    rerender(<OrdersTableCard {...props} isLoading={false} />);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getByText("No orders in this range.")).toBeInTheDocument();
    rerender(<OrdersTableCard {...props} isLoading={false} isError />);
    expect(screen.getByText("Could not load orders.")).toBeInTheDocument();
    expect(screen.queryByText("No orders in this range.")).not.toBeInTheDocument();
  });

  it("replaces live search skeletons with results and errors without replacing the search field", () => {
    const props = { query: "silk", setQuery: vi.fn(), onSelect: vi.fn() };
    const { rerender } = render(<StorefrontLiveSearch {...props} />);
    const field = screen.getByRole("searchbox");
    expect(screen.getByRole("status", { name: "Searching products" })).toBeInTheDocument();
    query.isPending = false;
    query.data = [{ id: "1", name: "Silk saree", collection: "Silk", price: 2000 }];
    rerender(<StorefrontLiveSearch {...props} />);
    expect(screen.queryByRole("status", { name: "Searching products" })).not.toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Silk saree/ })).toBeInTheDocument();
    expect(screen.getByRole("searchbox")).toBe(field);
    query.data = []; query.isError = true;
    rerender(<StorefrontLiveSearch {...props} />);
    expect(screen.getByText("Could not load products.")).toBeInTheDocument();
  });
});
