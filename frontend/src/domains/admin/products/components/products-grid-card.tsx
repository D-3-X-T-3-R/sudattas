"use client";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { Archive, Pencil, RotateCcw, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { CardsSkeleton } from "@/components/ui/skeleton";
import type { ProductListRow } from "@/lib/admin-queries";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { StatusBadge } from "@/components/admin/status-badge";

/** ProductStatuses.id for "archived" — matches the admin status dropdown's own hardcoded values. */
const ARCHIVED_STATUS_ID = "3";

interface ProductsGridCardProps {
  products: ProductListRow[];
  productsLoading: boolean;
  productsError: boolean;
  productsErrorUi?: { title?: string; message?: string } | null;
  categoryNameById: Record<string, string>;
  getThumbnail: (product: ProductListRow) => string | null;
  getProductStatusLabel: (statusId?: string | null) => string;
  onRetry: () => void;
  onOpenProduct: (product: ProductListRow) => void;
  onEditProduct: (product: ProductListRow) => void;
  onArchiveProduct: (product: ProductListRow) => void;
  onActivateProduct: (product: ProductListRow) => void;
  onPermanentlyDeleteProduct: (product: ProductListRow) => void;
}

export function ProductsGridCard({
  products,
  productsLoading,
  productsError,
  productsErrorUi,
  categoryNameById,
  getThumbnail,
  getProductStatusLabel,
  onRetry,
  onOpenProduct,
  onEditProduct,
  onArchiveProduct,
  onActivateProduct,
  onPermanentlyDeleteProduct,
}: ProductsGridCardProps) {
  return (
    <AdminTableCard title="Products" titleHidden>
      {productsError ? (
        <div className="rounded-md border border-[var(--color-gold)] bg-[var(--color-gold)]/15 px-4 py-3 text-sm text-[var(--color-gold-text)]">
          <p className="font-medium">{productsErrorUi?.title ?? "Could not load products."}</p>
          <p className="mt-1 text-xs">{productsErrorUi?.message ?? "Please try again."}</p>
          <Button variant="outline" size="sm" className="mt-2" onClick={onRetry}>
            Try again
          </Button>
        </div>
      ) : null}

      {productsLoading && !productsError ? (
        <CardsSkeleton className="sm:grid-cols-3 lg:grid-cols-4" count={8} actions />
      ) : null}

      {!productsLoading && !productsError && products.length === 0 ? (
        <p className="py-8 text-center text-sm text-[var(--color-muted)]">
          No products match these filters.
        </p>
      ) : null}

      {!productsLoading && !productsError && products.length > 0 ? (
        <div className="grid gap-3 sm:grid-cols-2 sm:gap-4 md:grid-cols-3 xl:grid-cols-4">
          {products.map((p) => {
            const thumb = getThumbnail(p);
            return (
              <article
                key={p.productId}
                className="flex overflow-hidden rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-white sm:flex-col"
              >
                <button type="button" aria-label={`View ${p.name} details`} onClick={() => onOpenProduct(p)} className="w-24 shrink-0 text-left sm:w-full">
                  <div className="h-full w-full sm:aspect-[3/4] sm:h-auto bg-[var(--color-surface-soft)]">
                    {thumb ? (
                      // eslint-disable-next-line @next/next/no-img-element
                      <img src={thumb} alt={p.name} className="h-full max-h-44 w-full object-cover sm:max-h-none" />
                    ) : (
                      <div className="flex h-full items-center justify-center text-sm text-[var(--color-muted)]">
                        No image
                      </div>
                    )}
                  </div>
                </button>

                <div className="flex min-w-0 flex-1 flex-col gap-1 p-3 sm:p-3.5">
                  <div className="flex items-center justify-between gap-2">
                    <button type="button" onClick={() => onOpenProduct(p)} className="line-clamp-2 min-h-11 min-w-0 text-left text-sm font-semibold text-[var(--color-ink)] hover:underline focus-visible:outline-2 focus-visible:outline-offset-2">{p.name}</button>
                    <StatusBadge
                      label={getProductStatusLabel(p.productStatusId)}
                      className="shrink-0 px-2 py-0.5 text-xs"
                    />
                  </div>
                  <p className="text-sm text-[var(--color-muted)]">
                    {categoryNameById[p.categoryId ?? ""] ?? p.categoryId ?? "-"}
                  </p>
                  <p className="flex flex-wrap items-baseline justify-between gap-x-3 text-sm">
                    <span className="font-semibold text-[var(--color-ink)]"><AdminAmount formatted={p.formatted} /></span>
                    <span className="text-[var(--color-muted)]">{p.stockQuantity == null ? "Stock not set" : <><AdminNumber value={p.stockQuantity} /> in stock</>}</span>
                  </p>

                  <div className="mt-auto flex items-center pt-2">
                    <Button
                      type="button"
                      variant="outline"
                      className="min-w-0 flex-1 px-2"
                      aria-label={`Edit ${p.name}`}
                      onClick={() => onEditProduct(p)}
                    >
                      <Pencil className="h-4 w-4" />
                      Edit
                    </Button>
                    {p.productStatusId === ARCHIVED_STATUS_ID ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        title="Activate"
                        className="text-[var(--color-green)]"
                        aria-label={`Activate ${p.name}`}
                        onClick={() => onActivateProduct(p)}
                      >
                        <RotateCcw />
                      </Button>
                    ) : (
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                        title="Archive"
                        aria-label={`Archive ${p.name}`}
                        onClick={() => onArchiveProduct(p)}
                      >
                        <Archive />
                      </Button>
                    )}
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                      aria-label={`Permanently delete ${p.name}`}
                      title="Delete permanently"
                      onClick={() => onPermanentlyDeleteProduct(p)}
                    >
                      <Trash2 />
                    </Button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      ) : null}
    </AdminTableCard>
  );
}
