import type { Metadata } from "next";
import { pageMetadata } from "@/lib/page-metadata";
import { StorefrontExploreListingPage } from "@/components/storefront-explore-listing-page";
import { CatalogDirectory } from "@/components/catalog-directory";

export const metadata: Metadata = pageMetadata("Explore Collections | Sudatta's Designer Boutique", "Explore sarees, kurtis and Indian occasion wear at Sudatta's Designer Boutique. Browse our collections and find pieces for everyday styling and special events.", "/collections");

export const dynamic = "force-dynamic";

export default function CollectionsIndexPage() {
  return <main><StorefrontExploreListingPage discovery={<CatalogDirectory allProducts />} /></main>;
}
