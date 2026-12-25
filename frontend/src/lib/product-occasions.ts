import { normalizeCatalogLabel } from "./catalog-labels";
export const MAX_PRODUCT_OCCASIONS = 20;

export function occasionValues(value?: string | null, values?: readonly string[] | null): string[] {
  let names: readonly string[] = values ?? [];
  if (values == null && value?.trim()) {
    try {
      const parsed: unknown = JSON.parse(value);
      names = Array.isArray(parsed) && parsed.every(name => typeof name === "string") ? parsed : [value];
    } catch { names = [value]; }
  }
  return [...new Set(names.map(normalizeCatalogLabel).filter(Boolean))];
}

export function encodeOccasions(values: readonly string[]): string {
  return JSON.stringify(occasionValues(undefined, values));
}

export function productOccasions(product: { occasion?: string | null; occasions?: readonly string[] | null }): string[] {
  return occasionValues(product.occasion, product.occasions);
}
