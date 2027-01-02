import "server-only";
import { cache } from "react";
import { gqlWithSession } from "@/lib/graphql-client";
import { fetchCategoriesWithSession } from "@/lib/storefront-queries";
import { mintGuestSessionIdSingleFlight, withRecoveredGuestSession } from "@/lib/server-guest-session";
import { forwardedIpHeadersFromCurrentRequest } from "@/lib/forwarded-ip";
import { isPublicCatalogName } from "@/lib/public-catalog";

export type CatalogLinkProduct = { productId: string; name: string; slug?: string | null };

/** Public active products only, paginated at the backend's 50-row limit. */
export const getPublicCatalog = cache(async () => {
  const headers = await forwardedIpHeadersFromCurrentRequest();
  const session = await mintGuestSessionIdSingleFlight(headers);
  const result = await withRecoveredGuestSession(session, headers, async (sessionId) => {
    const categories = await fetchCategoriesWithSession(sessionId, headers);
    const products = new Map<string, CatalogLinkProduct>();
    for (let offset = 0; offset < 5000; offset += 50) {
      const response = await gqlWithSession<{ searchProduct?: CatalogLinkProduct[] }>(sessionId,
        `query PublicCatalogLinks($search: SearchProduct!) { searchProduct(search: $search) { productId name slug } }`,
        { search: { limit: "50", offset: String(offset) } }, headers);
      const rows = response.searchProduct ?? [];
      for (const product of rows) {
        if (isPublicCatalogName(product.name)) products.set(product.productId, product);
      }
      if (rows.length < 50) return { categories, products: [...products.values()] };
    }
    throw new Error("Public catalog exceeds the supported directory size");
  });
  return result.value;
});
