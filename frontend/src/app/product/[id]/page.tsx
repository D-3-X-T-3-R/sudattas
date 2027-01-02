import { cache } from "react";
import type { Metadata } from "next";
import { headers } from "next/headers";
import { notFound, permanentRedirect } from "next/navigation";
import { ProductPageClient } from "@/components/product-page-client";
import type { Product } from "@/lib/schemas";
import type { CategoryRow, ProductListRowWithVariantStock } from "@/lib/graphql-types";
import { parsePaise, paiseToRupeesNumber } from "@/lib/money";
import {
  fetchProductByUrlKeyWithVariantStock,
  fetchCategoriesWithSession,
  fetchSizesWithSession,
  fetchProductsListWithSession,
  // Reviews/ratings are disabled in the frontend for now (backend + query kept intact — see
  // storefront-queries.ts and product-rating-widget.tsx — uncomment this and its usage below to
  // re-enable).
  // fetchProductRatingSummaryWithSession,
} from "@/lib/storefront-queries";
import type { ProductRatingSummary } from "@/lib/graphql-types";
import {
  mintGuestSessionIdSingleFlight,
  withRecoveredGuestSession,
} from "@/lib/server-guest-session";
import { forwardedIpHeadersFromCurrentRequest } from "@/lib/forwarded-ip";
import { siteUrl } from "@/lib/site-url";
import { safeJsonLd } from "@/lib/json-ld";
import { pageMetadata } from "@/lib/page-metadata";
import { productPath } from "@/lib/product-url";
import { commercePolicies } from "@/lib/commerce-policies";
import { productKnownStock } from "@/lib/product-stock";

interface ProductPageData {
  product: Product;
  sizes: { sizeId: string; sizeName: string }[];
  relatedProducts: Product[];
}

function absoluteImageUrl(base: string, image: string | undefined): string {
  if (!image) return `${base}/placeholder.jpg`;
  if (image.startsWith("http://") || image.startsWith("https://")) return image;
  return `${base}${image.startsWith("/") ? "" : "/"}${image}`;
}

function mapToStorefrontProduct(
  row: ProductListRowWithVariantStock,
  categoryById: Record<string, CategoryRow>,
  ratingSummary?: ProductRatingSummary
): Product {
  const pricePaise = parsePaise(row.amountPaise);
  const priceRupees = paiseToRupeesNumber(pricePaise);
  const priceFormatted = row.formatted?.trim() || undefined;
  const imageList = row.images?.filter(
    (i) => i.url || i.thumbnailUrl
  ) as { url?: string | null; thumbnailUrl?: string | null }[] | undefined;
  const allUrls =
    imageList?.map((i) => i.url || i.thumbnailUrl || "").filter(Boolean) ?? [];
  const imageUrl = allUrls[0] ?? "";
  const hoverUrl = allUrls[1] ?? imageUrl;

  return {
    id: row.productId,
    slug: row.slug ?? undefined,
    name: row.name,
    collection:
      (row.categoryId && categoryById[row.categoryId]?.name) || "Collection",
    exchangeEligible: row.categoryId ? categoryById[row.categoryId]?.exchangeEligible : undefined,
    price: priceRupees,
    pricePaise,
    priceFormatted,
    // Related-product cards don't render a rating, so we only fetch a real summary for the
    // primary product on this page and leave related ones at 0/0 rather than pay for N extra
    // rating queries per page load.
    rating: ratingSummary?.average ?? 0,
    reviews: ratingSummary?.count ?? 0,
    fabric: row.fabric ?? "",
    occasion: row.occasion ?? "",
    occasions: row.occasions ?? undefined,
    hasBlousePiece: row.hasBlousePiece ?? null,
    maxPerOrder: row.maxPerOrder ?? null,
    description: row.description ?? "",
    careInstructions: row.careInstructions ?? undefined,
    metaTitle: row.metaTitle ?? undefined,
    metaDescription: row.metaDescription ?? undefined,
    image: imageUrl,
    hoverImage: hoverUrl || undefined,
    images: allUrls.length > 0 ? allUrls : undefined,
    imageAlt: row.name,
    variantStock: row.variantStock ?? undefined,
  };
}

const getProductPageData = cache(async (id: string): Promise<ProductPageData | null> => {
  if (!id) return null;
  const forwardedHeaders = await forwardedIpHeadersFromCurrentRequest();
  const sessionId = await mintGuestSessionIdSingleFlight(forwardedHeaders);
  const recovered = await withRecoveredGuestSession(
    sessionId,
    forwardedHeaders,
    async (activeSessionId) => {
      const [row, categories, sizes] = await Promise.all([
        fetchProductByUrlKeyWithVariantStock(activeSessionId, id, forwardedHeaders),
        fetchCategoriesWithSession(activeSessionId, forwardedHeaders),
        fetchSizesWithSession(activeSessionId, forwardedHeaders),
      ]);
      const relatedRows = row?.categoryId
        ? await fetchProductsListWithSession(
            activeSessionId,
            { categoryId: row.categoryId, limit: "8" },
            forwardedHeaders
          )
        : [];
      // Reviews/ratings disabled in the frontend for now — see the import comment above.
      // const ratingSummary = row
      //   ? await fetchProductRatingSummaryWithSession(activeSessionId, id, forwardedHeaders)
      //   : undefined;
      const ratingSummary: ProductRatingSummary | undefined = undefined;
      return { row, categories, sizes, relatedRows, ratingSummary };
    }
  );

  const row = recovered.value.row;
  if (!row) return null;
  const categoryById: Record<string, CategoryRow> = {};
  for (const c of recovered.value.categories) {
    categoryById[c.categoryId] = c;
  }
  const relatedProducts = recovered.value.relatedRows
    .filter((r) => r.productId !== row.productId)
    .slice(0, 6)
    .map((r) => {
      const product = mapToStorefrontProduct(r, categoryById);
      // Cards link to the full PDP; don't serialize unused descriptions, full galleries,
      // SEO fields and variant rows for every related item into the page payload.
      return {
        id: product.id, slug: product.slug, name: product.name, collection: product.collection,
        price: product.price, pricePaise: product.pricePaise, priceFormatted: product.priceFormatted,
        image: product.image, hoverImage: product.hoverImage, imageAlt: product.imageAlt,
        stockQuantity: productKnownStock(product)?.toString(),
        rating: 0, reviews: 0, fabric: "", occasion: "", description: "",
      } satisfies Product;
    });
  return {
    product: mapToStorefrontProduct(row, categoryById, recovered.value.ratingSummary),
    sizes: recovered.value.sizes,
    relatedProducts,
  };
});

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  const data = await getProductPageData(id);
  if (!data) {
    notFound();
  }

  const { product } = data;
  const base = siteUrl();
  const image = absoluteImageUrl(base, product.image);
  const title = product.metaTitle?.trim() || `${product.name} | Sudatta's Designer Boutique`;
  const suppliedDescription = product.metaDescription?.trim() || product.description?.trim();
  const description = suppliedDescription && suppliedDescription.length >= 120
    ? suppliedDescription
    : `Discover ${product.name} from the ${product.collection} collection at Sudatta's Designer Boutique. Explore photos, fabric details, available sizes and care information.`;

  return pageMetadata(title, description, productPath(product), image);
}

export default async function ProductPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  const data = await getProductPageData(id);
  if (!data) {
    notFound();
  }

  const { product, sizes, relatedProducts } = data;
  if (id !== (product.slug || product.id)) permanentRedirect(productPath(product));
  const base = siteUrl();
  const productUrl = `${base}${productPath(product)}`;
  const image = absoluteImageUrl(base, product.image);
  const priceValue =
    product.pricePaise != null ? Number(product.pricePaise) / 100 : Number(product.price);
  const productJsonLd = {
    "@context": "https://schema.org",
    "@type": "Product",
    "@id": `${productUrl}#product`,
    name: product.name,
    description: product.description,
    image: [image],
    sku: product.id,
    category: product.collection,
    brand: {
      "@type": "Brand",
      name: "Sudatta's",
    },
    offers: {
      "@type": "Offer",
      ...commercePolicies(base),
      seller: { "@id": `${base}/#organization` },
      priceCurrency: "INR",
      price: Number(priceValue.toFixed(2)),
      availability: "https://schema.org/InStock",
      url: productUrl,
    },
    aggregateRating:
      product.rating > 0
        ? {
            "@type": "AggregateRating",
            ratingValue: product.rating,
            reviewCount: product.reviews ?? 1,
          }
        : undefined,
  };
  const breadcrumbJsonLd = {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      {
        "@type": "ListItem",
        position: 1,
        name: "Home",
        item: `${base}/`,
      },
      {
        "@type": "ListItem",
        position: 2,
        name: product.collection || "Products",
        item: `${base}/`,
      },
      {
        "@type": "ListItem",
        position: 3,
        name: product.name,
        item: productUrl,
      },
    ],
  };

  return (
    <>
      <script
        nonce={(await headers()).get("x-document-nonce") ?? undefined}
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: safeJsonLd(productJsonLd) }}
      />
      <script
        nonce={(await headers()).get("x-document-nonce") ?? undefined}
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: safeJsonLd(breadcrumbJsonLd) }}
      />
      <ProductPageClient product={product} sizes={sizes} relatedProducts={relatedProducts} />
    </>
  );
}


