import type { Metadata } from "next";
import { headers } from "next/headers";
import { productPath } from "@/lib/product-url";
import { notFound } from "next/navigation";
import { StorefrontCollectionPageContent } from "@/components/storefront-collection-page-content";
import { siteUrl } from "@/lib/site-url";
import { loadCollectionByCategorySlug } from "@/lib/storefront-collection-page";
import { safeJsonLd } from "@/lib/json-ld";
import { pageMetadata } from "@/lib/page-metadata";

export const dynamic = "force-dynamic";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
  const data = await loadCollectionByCategorySlug(slug).catch(() => null);
  if (!data) {
    return {
      title: "Collection Not Found | Sudatta's Designer Boutique",
      description: "The requested collection is unavailable.",
    };
  }
  return pageMetadata(
    `${data.categoryName} Collection | Sudatta's Boutique`,
    `Explore ${data.categoryName.toLowerCase()} at Sudatta's Designer Boutique. Browse available pieces, compare product details and find your next wardrobe addition.`,
    `/collections/${encodeURIComponent(data.categorySlug)}`,
  );
}

export default async function CollectionSlugPage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const data = await loadCollectionByCategorySlug(slug).catch(() => null);
  if (!data) notFound();

  const base = siteUrl();
  const collectionUrl = `${base}/collections/${encodeURIComponent(data.categorySlug)}`;
  const breadcrumbJsonLd = {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: "Home", item: `${base}/` },
      { "@type": "ListItem", position: 2, name: "Collections", item: `${base}/collections` },
      { "@type": "ListItem", position: 3, name: data.categoryName, item: collectionUrl },
    ],
  };
  const collectionJsonLd = {
    "@context": "https://schema.org",
    "@type": "CollectionPage",
    "@id": `${collectionUrl}#collection`,
    publisher: { "@id": `${base}/#organization` },
    name: `${data.categoryName} Collection`,
    url: collectionUrl,
    mainEntity: {
      "@type": "ItemList",
      itemListElement: data.products.map((product, index) => ({
        "@type": "ListItem",
        position: index + 1,
        url: `${base}${productPath(product)}`,
        name: product.name,
      })),
    },
  };

  return (
    <>
      <script
        nonce={(await headers()).get("x-document-nonce") ?? undefined}
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: safeJsonLd(breadcrumbJsonLd) }}
      />
      <script
        nonce={(await headers()).get("x-document-nonce") ?? undefined}
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: safeJsonLd(collectionJsonLd) }}
      />
      <StorefrontCollectionPageContent data={data} />
    </>
  );
}
