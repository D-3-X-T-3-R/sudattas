import type { Product } from "@/lib/schemas";

type Line = { qty: number; product: Pick<Product, "id" | "maxPerOrder"> };

/** How many of a product are in the bag. The limit counts every size and colour together. */
export function quantityInBag(lines: Line[], productId: string): number {
  return lines.reduce((sum, line) => (line.product.id === productId ? sum + line.qty : sum), 0);
}

export function orderLimitNote(maxPerOrder: number): string {
  return `Limit ${maxPerOrder} per order`;
}

/** Why `extra` more of a product can't go in the bag, or null when they can. */
export function orderLimitProblem(
  lines: Line[],
  product: Pick<Product, "id" | "name" | "maxPerOrder">,
  extra: number
): string | null {
  const inBag = quantityInBag(lines, product.id);
  // Some pages don't load the limit, but the bag always does.
  const max = product.maxPerOrder ?? lines.find((line) => line.product.id === product.id)?.product.maxPerOrder;
  if (!max || inBag + extra <= max) return null;
  const alreadyIn = inBag > 0 ? ` You already have ${inBag} in your bag.` : "";
  return `${product.name} is limited to ${max} per order.${alreadyIn}`;
}
