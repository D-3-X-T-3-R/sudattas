import { Package, Shirt, Truck } from "lucide-react";
import { isSareeCategory } from "@/lib/catalog-labels";
import type { Product } from "@/lib/schemas";

export function ProductInTheBox({ product }: { product: Product }) {
  const isSaree = isSareeCategory(product.collection);
  const includesBlousePiece = product.hasBlousePiece === true;
  const contents = isSaree ? "Saree only" : product.collection.trim() || "Product";

  return (
    <section aria-label="In the box" className="mt-6 space-y-3">
      {includesBlousePiece && (
        <div>
          <p className="mb-2 text-xs uppercase tracking-[0.12em] text-[var(--color-muted)]">Comes with</p>
          <div className="flex items-center gap-3 border border-[var(--color-line)] p-3">
            <span className="flex h-9 w-9 shrink-0 items-center justify-center bg-[var(--color-surface-soft)]">
              <Shirt className="h-4 w-4 text-[var(--color-muted)]" aria-hidden="true" />
            </span>
            <p className="text-sm text-[var(--color-ink)]">
              {isSaree ? "A blouse piece comes with the saree" : "A blouse piece is included"}
            </p>
          </div>
        </div>
      )}
      <div className="border-l-2 border-[var(--color-gold)] bg-[var(--color-surface-soft)] px-3 py-3.5">
        <h2 className="flex items-center gap-2 text-xs font-normal uppercase tracking-[0.12em] text-[var(--color-muted)]">
          <Package className="h-3.5 w-3.5 text-[var(--color-gold-text)]" aria-hidden="true" />
          In the box
        </h2>
        <p className="mt-1.5 text-sm text-[var(--color-ink)]">{contents}</p>
        <p className="mt-2 flex items-center gap-2 text-xs text-[var(--color-muted)]">
          <Truck className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
          <span>Usually dispatched in <strong className="font-semibold text-[var(--color-ink)]">3 - 4 days</strong></span>
        </p>
      </div>
    </section>
  );
}
