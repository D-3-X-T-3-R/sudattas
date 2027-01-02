import type { ReactNode } from "react";
import { Package, Shirt, Truck } from "lucide-react";
import { isSareeCategory } from "@/lib/catalog-labels";
import type { Product } from "@/lib/schemas";

/** One gold-edged panel for the facts shoppers check before buying. */
export function ProductFactsPanel({ children }: { children: ReactNode }) {
  return (
    <div className="mt-6 divide-y divide-[var(--color-line)] border-l-2 border-[var(--color-gold)] bg-[var(--color-surface-soft)] px-4 *:py-3.5">
      {children}
    </div>
  );
}

export const factHeadingClass = "flex items-center gap-2 text-sm font-semibold text-[var(--color-ink)]";
export const factIconClass = "h-4 w-4 shrink-0 text-[var(--color-gold-text)]";
export const factTextClass = "mt-1 pl-6 text-sm leading-relaxed text-[var(--color-muted)]";

export function ProductDispatch() {
  return (
    <section aria-label="Delivery">
      <h2 className={factHeadingClass}><Truck className={factIconClass} aria-hidden="true" />Delivery</h2>
      <p className={factTextClass}>Usually dispatched in 3 - 4 days</p>
    </section>
  );
}

export function ProductInTheBox({ product }: { product: Product }) {
  const isSaree = isSareeCategory(product.collection);
  // Sarees always read "Saree only" here; a blouse piece gets its own row.
  const contents = isSaree ? "Saree only" : product.collection.trim() || "Product";
  return (
    <>
      {product.hasBlousePiece === true ? (
        <section aria-label="Comes with">
          <h2 className={factHeadingClass}><Shirt className={factIconClass} aria-hidden="true" />Comes with</h2>
          <p className={factTextClass}>{isSaree ? "A blouse piece comes with the saree" : "A blouse piece is included"}</p>
        </section>
      ) : null}
      <section aria-label="In the box">
        <h2 className={factHeadingClass}><Package className={factIconClass} aria-hidden="true" />In the box</h2>
        <p className={factTextClass}>{contents}</p>
      </section>
    </>
  );
}
