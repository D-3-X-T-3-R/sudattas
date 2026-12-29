"use client";

import { CardsSkeleton } from "@/components/ui/skeleton";

import { useEffect, useMemo, useState } from "react";
import type { CatalogSize } from "@/components/wishlist-grid";
import { WishlistGrid } from "@/components/wishlist-grid";
import { PageShell, SectionHeader } from "@/components/ui/page-shell";
import { flyToIcon, productPhoto } from "@/lib/fly-to-icon";
import { useStorefront } from "@/context/storefront-context";
import { ensureGuestSession, getGuestSessionId } from "@/lib/session";
import type { Product } from "@/lib/schemas";

const WISHLIST_CATALOG_CACHE_KEY = "sudattas_wishlist_catalog_v1";
const WISHLIST_CATALOG_CACHE_TTL_MS = 5 * 60 * 1000;

type WishlistCatalogCache = {
  savedAt: number;
  products: Product[];
  sizes: CatalogSize[];
};

function readWishlistCatalogCache(): WishlistCatalogCache | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.sessionStorage.getItem(WISHLIST_CATALOG_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as WishlistCatalogCache;
    if (!parsed || typeof parsed.savedAt !== "number") return null;
    if (Date.now() - parsed.savedAt > WISHLIST_CATALOG_CACHE_TTL_MS) return null;
    return {
      savedAt: parsed.savedAt,
      products: Array.isArray(parsed.products) ? parsed.products : [],
      sizes: Array.isArray(parsed.sizes) ? parsed.sizes : [],
    };
  } catch {
    return null;
  }
}

function writeWishlistCatalogCache(products: Product[], sizes: CatalogSize[]) {
  if (typeof window === "undefined") return;
  try {
    const payload: WishlistCatalogCache = { savedAt: Date.now(), products, sizes };
    window.sessionStorage.setItem(WISHLIST_CATALOG_CACHE_KEY, JSON.stringify(payload));
  } catch {
    // Ignore cache write failures (private mode/quota).
  }
}

export default function WishlistPage() {
  const { wishlist, toggleWish, addToCart } = useStorefront();
  const [catalogProducts, setCatalogProducts] = useState<Product[]>([]);
  const [catalogSizes, setCatalogSizes] = useState<CatalogSize[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let cancelled = false;
    const cached = readWishlistCatalogCache();
    if (cached) {
      setCatalogProducts(cached.products);
      setCatalogSizes(cached.sizes);
      setLoading(false);
    }
    void (async () => {
      await ensureGuestSession();
      const sid = getGuestSessionId();
      const headers: Record<string, string> = {};
      if (sid) headers["X-Session-Id"] = sid;
      try {
        const [productsRes, sizesRes] = await Promise.all([
          fetch("/api/products", { headers }),
          sid
            ? fetch("/api/sizes", { headers: { "x-session-id": sid } })
            : Promise.resolve(null as Response | null),
        ]);
        const data = (await productsRes.json()) as { products?: Product[] } | Product[];
        const list = Array.isArray(data) ? data : data.products ?? [];
        let nextSizes: CatalogSize[] = [];
        if (sizesRes) {
          const sd = (await sizesRes.json()) as { sizes?: CatalogSize[] };
          nextSizes = sd.sizes ?? [];
        }
        writeWishlistCatalogCache(list, nextSizes);
        if (!cancelled) setCatalogProducts(list);
        if (!cancelled) setCatalogSizes(nextSizes);
      } catch {
        if (!cancelled) {
          setCatalogProducts([]);
          setCatalogSizes([]);
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const wishedProducts = useMemo(
    () => catalogProducts.filter((p) => wishlist[p.id]),
    [catalogProducts, wishlist]
  );

  return (
    <PageShell>
      <SectionHeader headingAs="h1" title="Saved Favourites" className="pb-3 lg:pb-4" />

      <div className="mt-5">
        {loading ? (
          <CardsSkeleton count={4} className="lg:grid-cols-4" label="Loading saved favourites" />
        ) : (
          <WishlistGrid
            products={wishedProducts}
            catalogSizes={catalogSizes}
            onRemove={toggleWish}
            onAddToBag={async (p, sizeName) => {
              if (await addToCart(p, 1, sizeName)) flyToIcon("bag", productPhoto(p.id));
            }}
          />
        )}
      </div>
    </PageShell>
  );
}
