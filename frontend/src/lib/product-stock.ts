import type { Product } from "@/lib/schemas";

export function productKnownStock(product: Pick<Product, "variantStock" | "stockQuantity">): number | null {
  if (product.variantStock && product.variantStock.length > 0) {
    return product.variantStock.reduce((sum, row) => sum + Math.max(0, row.quantity), 0);
  }
  const stock = product.stockQuantity?.trim();
  if (!stock) return null;
  const parsed = Number.parseInt(stock, 10);
  return Number.isFinite(parsed) ? Math.max(0, parsed) : null;
}
