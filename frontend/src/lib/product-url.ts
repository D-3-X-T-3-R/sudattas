/** Internal numeric IDs remain commerce keys; only this helper builds public URLs. */
export function productPath(product: { id: string; slug?: string | null }): string {
  return `/product/${encodeURIComponent(product.slug || product.id)}`;
}
