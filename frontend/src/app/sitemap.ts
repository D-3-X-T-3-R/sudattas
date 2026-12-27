import type { MetadataRoute } from "next";
import { siteUrl } from "@/lib/site-url";
import { getPublicCatalog } from "@/lib/public-catalog-server";
import { isPublicCatalogName, slugifyCategoryName } from "@/lib/storefront-collection-page";
import { productPath } from "@/lib/product-url";

const PUBLIC_ROUTES = ["/", "/collections", "/journal", "/shipping-policy", "/returns-exchanges", "/privacy-policy", "/terms-conditions", "/contact-support", "/about", "/cancellation-policy", "/payment-guide", "/size-fit-guide"];

// Catalog availability is a runtime concern, never a prerequisite for compiling the app.
export const dynamic = "force-dynamic";

/** Match the exact canonical URLs used by storefront links, including legacy products. */
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const base = siteUrl();
  const catalog = await getPublicCatalog();
  const paths = new Set(PUBLIC_ROUTES);
  for (const category of catalog.categories) {
    if (isPublicCatalogName(category.name)) paths.add(`/collections/${slugifyCategoryName(category.name)}`);
  }
  for (const product of catalog.products) paths.add(productPath({ id: product.productId, slug: product.slug }));
  return [...paths].map(path => ({
    url: `${base}${path === "/" ? "" : path}`,
    changeFrequency: path.startsWith("/product/") || path === "/" ? "daily" : "weekly",
    priority: path === "/" ? 1 : path.startsWith("/product/") ? 0.9 : 0.7,
  }));
}
