import type { SVGProps } from "react";
import { orderLimitNote } from "@/lib/order-limit";
import type { CartLine, Product } from "@/lib/schemas";

type CatalogSize = { sizeId: string; sizeName: string };
type IconProps = SVGProps<SVGSVGElement>;

/**
 * Why this line can't be ordered right now, or null when it can. `inBag` counts every size and
 * colour of its product in the bag.
 */
export function stockProblem(line: CartLine, inBag = line.qty): string | null {
  if (line.unavailable) return "No longer available";
  const variant = (line.product.variantStock ?? []).find((row) => row.sizeName === line.sizeName);
  if (!variant || variant.quantity >= line.qty) {
    const max = line.product.maxPerOrder;
    if (!max || inBag <= max) return null;
    return inBag > line.qty
      ? `${orderLimitNote(max)}, counting every size and colour. You have ${inBag} in your bag.`
      : `${orderLimitNote(max)}. Reduce the quantity to order.`;
  }
  if (variant.quantity <= 0) {
    // A sold-out size is missing from the size box, so the message has to name it.
    return variant.sizeName.toLowerCase() === "free size" ? "Out of stock" : `Size ${variant.sizeName} is out of stock`;
  }
  return `Only ${variant.quantity} left. Reduce the quantity to order.`;
}

/** "Silk · Banarasi", or whichever of the two the product has. */
export function fabricAndWeave(product: Pick<Product, "fabric" | "weave">): string {
  const fabric = product.fabric?.trim() ?? "";
  const weave = product.weave?.trim() ?? "";
  if (fabric.toLowerCase() === weave.toLowerCase()) return fabric;
  return [fabric, weave].filter(Boolean).join(" · ");
}

/** Only sizes that are in stock for this product. */
export function buildSizeOptions(product: Product, catalog: CatalogSize[]): CatalogSize[] {
  const stock = product.variantStock ?? [];
  const byId = new Map(stock.map((variant) => [variant.sizeId, variant]));

  if (catalog.length > 0) {
    const seenIds = new Set<string>();
    return catalog
      .filter((size) => size.sizeName.toLowerCase() !== "free size")
      .map((size) => {
        if (seenIds.has(size.sizeId)) return null;
        const variant = byId.get(size.sizeId);
        if (!variant || variant.quantity <= 0) return null;
        seenIds.add(size.sizeId);
        return { sizeId: size.sizeId, sizeName: size.sizeName };
      })
      .filter((value): value is CatalogSize => value !== null);
  }

  const seen = new Set<string>();
  return stock
    .filter((variant) => {
      if (variant.sizeName.toLowerCase() === "free size") return false;
      if (variant.quantity <= 0) return false;
      if (seen.has(variant.sizeId)) return false;
      seen.add(variant.sizeId);
      return true;
    })
    .map((variant) => ({ sizeId: variant.sizeId, sizeName: variant.sizeName }));
}

export function CheckIcon(props: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...props}>
      <path d="m5 12 5 5L20 7" />
    </svg>
  );
}

export function BagIcon(props: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...props}>
      <path d="M6 8h12l-1 11H7L6 8Z" />
      <path d="M9 8a3 3 0 0 1 6 0" />
    </svg>
  );
}

export function ArrowRightIcon(props: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...props}>
      <path d="M5 12h14" />
      <path d="m13 5 7 7-7 7" />
    </svg>
  );
}
