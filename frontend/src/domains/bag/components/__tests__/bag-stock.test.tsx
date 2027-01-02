import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { CartLine } from "@/lib/schemas";
import { BagLineCard } from "@/domains/bag/components/bag-line-card";
import { fabricAndWeave, stockProblem } from "@/domains/bag/components/bag-shared";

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

function show(value: CartLine, inBag = value.qty) {
  render(
    <BagLineCard
      line={value} inBag={inBag} catalogSizes={[]} isSelected={false} isSizeMenuOpen={false} reduceMotion
      onOpenSizeChange={vi.fn()} onSelect={vi.fn()} onDec={vi.fn()} onInc={vi.fn()} onRemove={vi.fn()}
      onMoveToWishlist={vi.fn()} onReplaceSize={vi.fn()}
    />
  );
}

describe("sold-out items in the bag", () => {
  it("explains what is wrong with the stock", () => {
    expect(stockProblem(line(5))).toBeNull();
    expect(stockProblem(line(0))).toBe("Size M is out of stock");
    const freeSize = line(0);
    freeSize.sizeName = "Free Size";
    freeSize.product.variantStock![0].sizeName = "Free Size";
    expect(stockProblem(freeSize)).toBe("Out of stock");
    expect(stockProblem(line(2, 3))).toContain("Only 2 left");
    expect(stockProblem({ ...line(0), sizeName: "Unknown" } as CartLine)).toBeNull();
  });

  it("can't be selected for checkout", () => {
    show(line(0));
    expect(screen.getByText("Size M is out of stock")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /can't be selected/ })).toBeDisabled();
  });

  it("leaves available items selectable", () => {
    show(line(1));
    expect(screen.queryByText(/out of stock/i)).toBeNull();
    expect(screen.getByRole("button", { name: "Select Ivory Kurti" })).toBeEnabled();
  });
});

describe("items with a limit per order", () => {
  const limited = (qty: number, maxPerOrder = 2) => {
    const value = line(9, qty);
    return { ...value, product: { ...value.product, maxPerOrder } } as CartLine;
  };

  it("can't be ordered above the limit, counting every size and colour", () => {
    expect(stockProblem(limited(2), 2)).toBeNull();
    expect(stockProblem(limited(3), 3)).toBe("Limit 2 per order. Reduce the quantity to order.");
    expect(stockProblem(limited(1), 3)).toBe("Limit 2 per order, counting every size and colour. You have 3 in your bag.");
    expect(stockProblem({ ...limited(3), sizeName: "Unknown" } as CartLine, 3)).toContain("Limit 2 per order");
  });

  it("say why no more can be added", () => {
    show(limited(1), 2);
    expect(screen.getByText("Limit 2 per order")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Increase quantity/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Select Ivory Kurti" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Size M" })).toBeInTheDocument();
  });

  it("can only be reduced or removed while above it", () => {
    show(limited(3));
    expect(screen.getByRole("button", { name: /can't be selected/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Increase quantity/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: /Decrease quantity/ })).toBeEnabled();
    // Another size is added as a new item, which would be refused and lose this one.
    expect(screen.queryByRole("button", { name: "Size M" })).toBeNull();
  });

  it("leave the rest alone", () => {
    show(line(9, 5));
    expect(screen.queryByText(/per order/)).toBeNull();
    expect(screen.getByRole("button", { name: /Increase quantity/ })).toBeEnabled();
  });
});

describe("items taken off sale while in the bag", () => {
  const withdrawn = { ...line(5), unavailable: true } as CartLine;

  it("say so, even when there is stock", () => {
    expect(stockProblem(withdrawn)).toBe("No longer available");
    expect(stockProblem({ ...line(5), unavailable: false } as CartLine)).toBeNull();
  });

  it("can only be removed", () => {
    show(withdrawn);
    expect(screen.getByText("No longer available")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /can't be selected/ })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Remove Ivory Kurti from bag" })).toBeEnabled();
    expect(screen.queryByRole("group", { name: /Quantity/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Size M" })).toBeNull();
    expect(screen.queryByRole("button", { name: /Move to wishlist/ })).toBeNull();
  });
});

describe("the line under the product name", () => {
  it("joins fabric and weave, and copes when either is missing", () => {
    expect(fabricAndWeave({ fabric: "Silk", weave: "Banarasi" })).toBe("Silk · Banarasi");
    expect(fabricAndWeave({ fabric: "Silk" })).toBe("Silk");
    expect(fabricAndWeave({ fabric: " ", weave: "Jamdani" })).toBe("Jamdani");
    expect(fabricAndWeave({ fabric: "Khadi", weave: "khadi" })).toBe("Khadi");
    expect(fabricAndWeave({ fabric: "" })).toBe("");
  });

  it("never shows the collection", () => {
    const value = line(1);
    value.product = { ...value.product, collection: "Collection", weave: "Banarasi" };
    show(value);
    expect(screen.getByText("Silk · Banarasi")).toBeInTheDocument();
    expect(screen.queryByText(/Collection/)).toBeNull();
  });
});

it("labels the size and quantity controls", () => {
  show(line(1));
  expect(screen.getByRole("button", { name: "Size M" })).toBeInTheDocument();
  expect(screen.getByRole("group", { name: "Quantity for Ivory Kurti" })).toHaveTextContent("Qty");
});
