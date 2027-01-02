"use client";
import { productPath } from "@/lib/product-url";

import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { Input } from "@/components/ui/input";
import { formatProductPrice } from "@/lib/money";
import { isPublicCatalogName } from "@/lib/public-catalog";
import type { Product } from "@/lib/schemas";
import { RowsSkeleton } from "@/components/ui/skeleton";

async function loadSearchCatalog(signal: AbortSignal): Promise<Product[]> {
  const response = await fetch("/api/products", { signal });
  if (!response.ok) throw new Error("Could not load product search.");
  const data = await response.json() as { products: Product[]; error: string | null };
  if (data.error) throw new Error(data.error);
  return data.products.filter((product) => isPublicCatalogName(product.collection));
}

export function StorefrontLiveSearch({ query, setQuery, onSelect }: {
  query: string;
  setQuery: (value: string) => void;
  onSelect: () => void;
}) {
  const catalog = useQuery({
    queryKey: ["storefront", "live-search-catalog"],
    queryFn: ({ signal }) => loadSearchCatalog(signal),
    staleTime: 60_000,
  });
  const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const matches = terms.length
    ? (catalog.data ?? []).filter((product) => {
        const searchable = [product.name, product.collection, product.fabric, product.weave, product.occasion, product.description]
          .join(" ").toLowerCase();
        return terms.every((term) => searchable.includes(term));
      })
    : [];

  return (
    <div role="search" aria-label="Storefront product search">
      <Input type="search" aria-label="Search products" value={query} onChange={(event) => setQuery(event.target.value)}
        placeholder="Search collections, fabrics, styles" className="h-9" autoFocus />
      {terms.length > 0 && (
        <>
          {catalog.isPending ? <RowsSkeleton label="Searching products" rows={3} /> : <p role="status" className="px-2 pt-2 text-xs text-[var(--color-muted)]">
            {catalog.isError ? "Could not load products." :
              matches.length ? `${matches.length} matching ${matches.length === 1 ? "product" : "products"}` : "No matching products."}
          </p>}
          <ul className="mt-1 max-h-[45dvh] overflow-y-auto overscroll-contain">
            {matches.map((product) => (
              <li key={product.id}>
                <Link href={productPath(product)} onClick={onSelect}
                  className="flex min-w-0 items-center justify-between gap-3 rounded px-2 py-2 text-sm text-[var(--color-ink)] hover:bg-[var(--color-surface-soft)] focus-visible:outline-2 focus-visible:outline-[var(--color-green)]">
                  <span className="min-w-0 break-words">{product.name}
                    <span className="block text-xs text-[var(--color-muted)]">{product.collection}</span>
                  </span>
                  <span className="shrink-0 text-[var(--color-green)]">{formatProductPrice(product)}</span>
                </Link>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}
