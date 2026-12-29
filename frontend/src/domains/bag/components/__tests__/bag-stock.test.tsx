import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CartLine } from "@/lib/schemas";
import { BagLineCard } from "@/domains/bag/components/bag-line-card";
import { stockProblem } from "@/domains/bag/components/bag-shared";

const line = (quantity: number, qty = 1) =>
  ({
    id: "1",
    qty,
    sizeName: "M",
    product: {
      id: "9", name: "Ivory Kurti", price: 100, pricePaise: 10000, collection: "Kurti", fabric: "Silk", image: "",
      variantStock: [{ variantId: "3", sizeId: "2", sizeName: "M", quantity }],
    },
  }) as unknown as CartLine;

function show(value: CartLine) {
  render(
    <BagLineCard
      line={value} catalogSizes={[]} isSelected={false} isSizeMenuOpen={false} reduceMotion
      onOpenSizeChange={vi.fn()} onSelect={vi.fn()} onDec={vi.fn()} onInc={vi.fn()} onRemove={vi.fn()}
      onMoveToWishlist={vi.fn()} onReplaceSize={vi.fn()}
    />
  );
}

describe("sold-out items in the bag", () => {
  it("explains what is wrong with the stock", () => {
    expect(stockProblem(line(5))).toBeNull();
    expect(stockProblem(line(0))).toBe("Out of stock");
    expect(stockProblem(line(2, 3))).toContain("Only 2 left");
    expect(stockProblem({ ...line(0), sizeName: "Unknown" } as CartLine)).toBeNull();
  });

  it("can't be selected for checkout", () => {
    show(line(0));
    expect(screen.getByText("Out of stock")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /can't be selected/ })).toBeDisabled();
  });

  it("leaves available items selectable", () => {
    show(line(1));
    expect(screen.queryByText("Out of stock")).toBeNull();
    expect(screen.getByRole("button", { name: "Select Ivory Kurti" })).toBeEnabled();
  });
});
