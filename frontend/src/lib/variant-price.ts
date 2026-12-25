import type { Product } from "@/lib/schemas";
import { formatInrFromPaise, parsePaise } from "@/lib/money";

export function productWithVariantPrice(product: Product, variantId?: string): Product {
  const variant = product.variantStock?.find((row) => row.variantId === variantId);
  const extra = parsePaise(variant?.additionalPricePaise);
  if (!extra) return product;
  const pricePaise = (product.pricePaise ?? Math.round(product.price * 100)) + extra;
  return { ...product, pricePaise, price: pricePaise / 100, priceFormatted: formatInrFromPaise(pricePaise) };
}

export function selectedVariantProduct(product: Product, sizeName: string | null): Product {
  const variant = sizeName == null ? product.variantStock?.[0]
    : product.variantStock?.find((row) => row.sizeName === sizeName);
  return productWithVariantPrice(product, variant?.variantId);
}
