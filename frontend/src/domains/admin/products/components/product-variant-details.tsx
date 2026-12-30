"use client";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { Button } from "@/components/ui/button";
import { RowsSkeleton } from "@/components/ui/skeleton";
import { parsePaise } from "@/lib/money";
import type { ProductListRowWithVariantStock } from "@/lib/graphql-types";

export function ProductVariantDetails({ product, loading, error, onRetry }: {
  product?: ProductListRowWithVariantStock;
  loading: boolean;
  error: boolean;
  onRetry: () => void;
}) {
  const variants = product?.variantStock ?? [];
  const basePrice = product?.amountPaise?.trim() ? parsePaise(product.amountPaise) : null;
  return <section aria-labelledby="preview-variants-title" className="mt-6 border-t border-[var(--color-line)] pt-5">
    <h3 id="preview-variants-title" className="text-base font-semibold text-[var(--color-ink)]">Variants</h3>
    <p className="mt-1 text-sm text-[var(--color-muted)]">Final price includes the product&apos;s base price and the variant&apos;s extra price.</p>
    {loading ? <RowsSkeleton label="Loading variant details" rows={3} /> : error ? (
      <div role="alert" className="mt-3 rounded-lg border border-[var(--color-error)] bg-[var(--color-error)]/10 p-4 text-sm text-[var(--color-error)]">
        <p data-error="true">Could not load current variant details.</p>
        <Button type="button" variant="outline" className="mt-3" onClick={onRetry}>Try again</Button>
      </div>
    ) : variants.length === 0 ? (
      <p className="mt-3 text-sm text-[var(--color-muted)]">No variants have been added for this product.</p>
    ) : <div className="mt-4 grid gap-3 sm:grid-cols-2">
      {variants.map((variant, index) => {
        const extraPrice = parsePaise(variant.additionalPricePaise);
        const color = variant.colorName || (variant.colorId ? `Color #${variant.colorId}` : "No color specified");
        const status = variant.quantity <= 0 ? "Out of stock"
          : variant.quantity <= (variant.reorderLevel ?? 0) ? "Low stock" : "In stock";
        return <article key={variant.variantId ?? index} aria-label={`Variant ${variant.variantId ?? index + 1}`}
          className="min-w-0 rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-white/50 p-4">
          <h4 className="break-words font-semibold text-[var(--color-ink)]">{variant.sizeName || "Free Size"} &middot; {color}</h4>
          <p className="mt-1 text-xs text-[var(--color-muted)]">Variant #{variant.variantId ?? index + 1} &middot; {status}</p>
          <dl className="mt-3 grid grid-cols-2 gap-x-3 gap-y-3 text-sm">
            <div><dt className="text-[var(--color-muted)]">Stock available</dt><dd className="font-semibold"><AdminNumber value={variant.quantity} /></dd></div>
            <div><dt className="text-[var(--color-muted)]">Reorder level</dt><dd><AdminNumber value={variant.reorderLevel ?? 0} /></dd></div>
            <div><dt className="text-[var(--color-muted)]">Extra price</dt><dd><AdminAmount paise={extraPrice} /></dd></div>
            <div><dt className="text-[var(--color-muted)]">Final price</dt><dd className="break-words font-semibold text-[var(--color-green)]"><AdminAmount paise={basePrice == null ? null : basePrice + extraPrice} /></dd></div>
          </dl>
        </article>;
      })}
    </div>}
  </section>;
}
