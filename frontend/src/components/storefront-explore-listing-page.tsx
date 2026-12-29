"use client";

import { useEffect } from "react";
import { useRouter } from "next/navigation";
import { useStorefront } from "@/context/storefront-context";
import { useStorefrontCatalog } from "@/domains/storefront/hooks/use-storefront-catalog";
import { ensureGuestSession } from "@/lib/session";
import { ExploreSection } from "@/components/explore-section";
import { Footer } from "@/components/footer";
import { CatalogSectionSkeleton } from "@/components/page-skeletons";
import { useToast } from "@/components/ui/toast";
import { finishProductReturnTransition, navigateToProductWithTransition } from "@/lib/product-page-transition";
import { Button } from "@/components/ui/button";
import { X } from "lucide-react";

export function StorefrontExploreListingPage({ discovery }: { discovery?: React.ReactNode }) {
  const router = useRouter();
  const { wishlist, toggleWish } = useStorefront();
  const { showToast } = useToast();
  const catalog = useStorefrontCatalog({ showToast });

  useEffect(() => {
    void ensureGuestSession();
  }, []);

  useEffect(() => {
    if (!catalog.loadingProducts) finishProductReturnTransition();
  }, [catalog.loadingProducts]);

  return (
    <div className="storefront-page bg-[var(--background)] text-[var(--foreground)]">
      <h1 className="sr-only">Explore Sudatta&apos;s Collections</h1>
      {catalog.productsError && !catalog.productsBannerDismissed ? (
        <div className="border-b border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
          <div className="mx-auto flex max-w-[var(--container-max)] items-start justify-between gap-3 px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]">
            <p className="min-w-0">
              <strong>Catalog temporarily unavailable.</strong> We could not load products right
              now. {catalog.productsError}
            </p>
            <Button
              type="button"
              onClick={() => catalog.setProductsBannerDismissed(true)}
              variant="ghost" size="icon" className="-my-2 hover:bg-amber-200/50"
              aria-label="Dismiss"
            >
              <X aria-hidden="true" />
            </Button>
          </div>
        </div>
      ) : null}

      {catalog.loadingProducts ? (
        <CatalogSectionSkeleton id="explore" />
      ) : (
        <ExploreSection
          catalog={catalog}
          wishlist={wishlist}
          onToggleWish={toggleWish}
          onQuickView={(product, origin) => navigateToProductWithTransition(router, product, origin)}
        />
      )}

      {discovery}
      <Footer />
    </div>
  );
}
