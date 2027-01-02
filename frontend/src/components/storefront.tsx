"use client";

import { useEffect } from "react";
import dynamic from "next/dynamic";
import { usePathname, useRouter } from "next/navigation";
import { useReducedMotion } from "framer-motion";
import { useStorefront } from "@/context/storefront-context";
import { useStorefrontCatalog } from "@/domains/storefront/hooks/use-storefront-catalog";
import { useStorefrontNavigationEffects } from "@/domains/storefront/hooks/use-storefront-navigation-effects";
import { ensureGuestSession } from "@/lib/session";
import { MOBILE_ATELIER_PLAYLIST, MOBILE_BLOCK_PRINT_VIDEO } from "@/lib/storefront-media";
import { consumePendingHomeCollection, consumePendingHomeMood, goTo, PENDING_HOME_COLLECTION_EVENT, PENDING_HOME_MOOD_EVENT } from "@/hooks/use-scroll-to";
import { HeroSection } from "@/components/hero-section";
import { CollectionsSection } from "@/components/collections-section";
import { CategoriesSection } from "@/components/categories-section";
import { ShopSection } from "@/components/shop-section";
import { ExploreSection } from "@/components/explore-section";
import { FullBleedVideoSection } from "@/components/full-bleed-video-section";
// import { JournalTeaserSection } from "@/components/journal-teaser-section";
import { Section } from "@/components/ui/section";
import { TrustStrip } from "@/components/trust-strip";
import { useToast } from "@/components/ui/toast";
import { CatalogSectionSkeleton } from "@/components/page-skeletons";
import { FormSkeleton, Skeleton, SkeletonRegion } from "@/components/ui/skeleton";
import { finishProductReturnTransition, navigateToProductWithTransition } from "@/lib/product-page-transition";
import { Button } from "@/components/ui/button";
import { X } from "lucide-react";

const StorySection = dynamic(() => import("@/components/story-section").then((m) => m.StorySection), {
  loading: () => (
    <Section id="story">
      <FormSkeleton label="Loading newsletter" />
    </Section>
  ),
});

const Footer = dynamic(() => import("@/components/footer").then((m) => m.Footer), {
  loading: () => (
    <footer className="bg-deep-feature py-14 lg:py-20">
      <div className="mx-auto max-w-[var(--container-max)] px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]">
        <SkeletonRegion label="Loading footer"><div className="grid grid-cols-2 gap-6 lg:grid-cols-4">
          {[0, 1, 2, 3].map(i => <div key={i} className="space-y-4"><Skeleton className="h-5 w-3/4 bg-white/20" /><Skeleton className="h-24 w-full bg-white/10" /></div>)}
        </div></SkeletonRegion>
      </div>
    </footer>
  ),
});

export function Storefront({ discovery }: { discovery?: React.ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();
  const reduceMotion = !!useReducedMotion();
  const { showToast } = useToast();
  const { wishlist, toggleWish } = useStorefront();

  const catalog = useStorefrontCatalog({ showToast });
  const {
    setCollection,
    products,
    productsError,
    productsBannerDismissed,
    setProductsBannerDismissed,
    categories,
    moods,
    loadingProducts,
    collectionOptions,
    applyShopMoodFilter,
  } = catalog;

  useStorefrontNavigationEffects({ pathname, reduceMotion, loadingProducts });

  useEffect(() => {
    if (!loadingProducts) finishProductReturnTransition();
  }, [loadingProducts]);

  useEffect(() => {
    void ensureGuestSession();
  }, []);

  useEffect(() => {
    const applyPendingCollection = () => {
      const pendingCollection = consumePendingHomeCollection();
      if (pendingCollection) setCollection(pendingCollection);
    };

    applyPendingCollection();

    const onPendingCollection = (event: Event) => {
      if (event instanceof CustomEvent && typeof event.detail === "string") {
        consumePendingHomeCollection();
        setCollection(event.detail);
        return;
      }
      applyPendingCollection();
    };

    window.addEventListener(PENDING_HOME_COLLECTION_EVENT, onPendingCollection);
    return () => window.removeEventListener(PENDING_HOME_COLLECTION_EVENT, onPendingCollection);
  }, [setCollection]);

  useEffect(() => {
    const applyPendingMood = () => {
      if (loadingProducts) return;
      const moodId = consumePendingHomeMood();
      if (moodId) void applyShopMoodFilter(moodId);
    };
    applyPendingMood();
    window.addEventListener(PENDING_HOME_MOOD_EVENT, applyPendingMood);
    return () => window.removeEventListener(PENDING_HOME_MOOD_EVENT, applyPendingMood);
  }, [loadingProducts, applyShopMoodFilter]);

  const goToWithMotion = (id: string, instant?: boolean) => goTo(id, instant ?? reduceMotion);

  return (
    <div id="top" className="storefront-page text-[var(--foreground)]">
      <HeroSection />
      <Section compact className="pt-5">
        <TrustStrip />
      </Section>

      {productsError && !productsBannerDismissed && (
        <div className="border-b border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
          <div className="mx-auto flex max-w-[var(--container-max)] items-start justify-between gap-3 px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]">
            <p className="min-w-0">
              <strong>Catalog temporarily unavailable.</strong> We could not load products right now. {productsError}
            </p>
            <Button
              type="button"
              onClick={() => setProductsBannerDismissed(true)}
              variant="ghost" size="icon" className="-my-2 hover:bg-amber-200/50"
              aria-label="Dismiss"
            >
              <X aria-hidden="true" />
            </Button>
          </div>
        </div>
      )}

      {loadingProducts && categories.length === 0 ? <CatalogSectionSkeleton id="category-collections" label="Loading categories" categories /> : <CategoriesSection
        categories={categories.filter((category) => collectionOptions.includes(category.name))}
        onPickCategory={(name) => setCollection(name)}
        reduceMotion={reduceMotion}
      />}

      {loadingProducts && moods.length === 0 ? <CatalogSectionSkeleton id="collections" label="Loading moods and collections" categories /> : <CollectionsSection
        setCollection={setCollection}
        moods={moods}
        onPickMood={(mood) => {
          void applyShopMoodFilter(mood.moodId);
        }}
        reduceMotion={reduceMotion}
      />}

      <FullBleedVideoSection
        id="block-print-story"
        src="/videos/web/block-print-desktop.mp4"
        mobileSrc={MOBILE_BLOCK_PRINT_VIDEO}
        kicker="The Block Print Story"
        heading="Print, stitch, rhythm, and patience."
        body="Every print begins with touch, pressure, rhythm, and care. We choose each piece for its textile character, quiet irregularities, and boutique finish."
        align="right"
      />

      {loadingProducts ? (
        <CatalogSectionSkeleton id="shop" label="Loading featured products" featured />
      ) : (
        <ShopSection
          products={products}
          wishlist={wishlist}
          onToggleWish={toggleWish}
          onQuickView={(product, origin) => navigateToProductWithTransition(router, product, origin)}
          onViewAll={() => {
            catalog.setSort("Featured");
            goTo("explore", reduceMotion);
          }}
        />
      )}

      <FullBleedVideoSection
        src="/videos/web/atelier-desktop.mp4"
        mobilePlaylist={MOBILE_ATELIER_PLAYLIST}
        kicker="Sudatta's Atelier"
        heading="Made to be worn, kept, and passed on."
        body="From loom to wardrobe, every piece is finished by hand, in small batches, with time-honoured techniques."
      />

      {loadingProducts ? (
        <CatalogSectionSkeleton id="explore" />
      ) : (
        <ExploreSection
          catalog={catalog}
          wishlist={wishlist}
          onToggleWish={toggleWish}
          onQuickView={(product, origin) => navigateToProductWithTransition(router, product, origin)}
        />
      )}

      {/* <JournalTeaserSection /> */}
      <StorySection />
      {discovery}
      <Footer goTo={goToWithMotion} />


    </div>
  );
}
