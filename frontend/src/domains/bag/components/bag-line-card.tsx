import Link from "next/link";
import { productPath } from "@/lib/product-url";
import { motion } from "framer-motion";
import { Minus, Plus } from "lucide-react";
import type { CartLine, Product } from "@/lib/schemas";
import { cn } from "@/lib/utils";
import { formatInrFromPaise } from "@/lib/money";
import { orderLimitNote } from "@/lib/order-limit";
import { BagSizeDropdown } from "@/domains/bag/components/bag-size-dropdown";
import { CheckIcon, buildSizeOptions, fabricAndWeave, stockProblem } from "@/domains/bag/components/bag-shared";

type CatalogSize = { sizeId: string; sizeName: string };

type BagLineCardProps = {
  line: CartLine;
  /** How many of this product are in the bag, in every size and colour. */
  inBag: number;
  catalogSizes: CatalogSize[];
  isSelected: boolean;
  isSizeMenuOpen: boolean;
  reduceMotion: boolean;
  onOpenSizeChange: (isOpen: boolean) => void;
  onSelect: () => void;
  onDec: (id: string) => void;
  onInc: (id: string) => void;
  onRemove: (id: string) => Promise<void> | void;
  onMoveToWishlist: (line: CartLine) => Promise<void>;
  onReplaceSize: (line: CartLine, newSize: string) => Promise<void>;
};

export function BagLineCard({
  line,
  inBag,
  catalogSizes,
  isSelected,
  isSizeMenuOpen,
  reduceMotion,
  onOpenSizeChange,
  onSelect,
  onDec,
  onInc,
  onRemove,
  onMoveToWishlist,
  onReplaceSize,
}: BagLineCardProps) {
  const { id, product, qty, sizeName } = line;
  const options = buildSizeOptions(product as Product, catalogSizes);
  const hasCurrent = !!sizeName && options.some((option) => option.sizeName === sizeName);
  const problem = stockProblem(line, inBag);
  const max = product.maxPerOrder ?? null;
  const atLimit = max !== null && inBag >= max;
  const overLimit = max !== null && inBag > max;
  const descriptor = fabricAndWeave(product);

  return (
    <motion.article
      layout
      initial={reduceMotion ? false : { opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      exit={reduceMotion ? { opacity: 0 } : { opacity: 0, y: 8 }}
      transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
      className={cn(
        "relative grid grid-cols-[5rem_minmax(0,1fr)] min-[375px]:grid-cols-[5.5rem_minmax(0,1fr)] gap-3 p-4 lg:grid-cols-[7.5rem_minmax(0,1fr)] lg:gap-6 lg:p-6",
        isSizeMenuOpen ? "z-20" : "z-0"
      )}
    >
      <div className="relative self-start">
        <Link
          data-product-photo={product.id}
          href={productPath(product)}
          className="block aspect-[2/3] w-full overflow-hidden rounded-[var(--radius-panel)] bg-[var(--color-surface-soft)]"
        >
          {product.image ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img src={product.image} alt={product.name} className="h-full w-full object-cover" />
          ) : null}
        </Link>
        <button
          type="button"
          onClick={onSelect}
          disabled={!!problem}
          aria-label={problem ? `${product.name} can't be selected: ${problem}` : `Select ${product.name}`}
          aria-pressed={isSelected}
          className="absolute left-0 top-0 flex h-11 w-11 items-start justify-start p-1.5 disabled:cursor-not-allowed disabled:opacity-60"
        >
          <span
            className={cn(
              "flex h-6 w-6 items-center justify-center rounded-[var(--radius-sm)] border transition-colors",
              isSelected
                ? "border-[var(--color-green)] bg-[var(--color-green)] text-white"
                : "border-[var(--color-muted)] bg-[var(--color-surface)] text-transparent"
            )}
          >
            <CheckIcon className="h-4 w-4" />
          </span>
        </button>
      </div>

      <div className="flex min-w-0 flex-col">
        <div className="lg:flex lg:items-start lg:justify-between lg:gap-6">
          <div className="min-w-0">
            <Link
              href={productPath(product)}
              className="line-clamp-2 text-base leading-snug text-[var(--color-green)] hover:underline lg:text-lg"
            >
              {product.name}
            </Link>
            {descriptor ? <p className="mt-0.5 text-sm text-[var(--color-muted)]">{descriptor}</p> : null}
          </div>
          <p className="mt-1 text-base font-semibold tabular-nums text-[var(--color-ink)] lg:mt-0 lg:shrink-0 lg:text-lg">
            {formatInrFromPaise(qty * (product.pricePaise ?? Math.round(product.price * 100)))}
          </p>
        </div>

        {problem ? <p className="mt-2 text-sm font-semibold text-[var(--color-error)]">{problem}</p> : null}

        {line.unavailable ? null : (
          <div className="mt-3 flex flex-wrap items-end gap-2 lg:mt-4">
            {/* Another size is added as a new item, which the limit would refuse. */}
            {options.length > 0 && !overLimit ? (
              <BagSizeDropdown
                options={options}
                sizeName={sizeName}
                hasCurrent={hasCurrent}
                onOpenChange={onOpenSizeChange}
                onSelectSize={(newSize) => onReplaceSize(line, newSize)}
              />
            ) : null}
            <div role="group" aria-label={`Quantity for ${product.name}`}>
              <span className="mb-1 block text-xs text-[var(--color-muted)]" aria-hidden="true">Qty</span>
              <div className="inline-flex items-center rounded-[var(--radius-control)] border border-[var(--color-line)] text-[var(--color-ink)]">
                <button
                  type="button"
                  onClick={() => onDec(id)}
                  aria-label={`Decrease quantity for ${product.name}`}
                  className="flex h-11 w-11 items-center justify-center rounded-[var(--radius-sm)] hover:bg-[var(--color-surface-soft)]"
                >
                  <Minus className="h-4 w-4" aria-hidden="true" />
                </button>
                <span className="min-w-5 text-center text-sm font-semibold tabular-nums">{qty}</span>
                <button
                  type="button"
                  onClick={() => onInc(id)}
                  disabled={atLimit}
                  aria-label={`Increase quantity for ${product.name}`}
                  className="flex h-11 w-11 items-center justify-center rounded-[var(--radius-sm)] hover:bg-[var(--color-surface-soft)] disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent"
                >
                  <Plus className="h-4 w-4" aria-hidden="true" />
                </button>
              </div>
            </div>
            {max !== null && atLimit && !problem ? (
              <p className="flex min-h-11 items-center text-xs text-[var(--color-muted)]">{orderLimitNote(max)}</p>
            ) : null}
          </div>
        )}

        <div className="-mb-2 mt-1 flex flex-wrap items-center gap-x-5 text-sm lg:mt-auto lg:pt-2">
          {line.unavailable ? null : (
            <button
              type="button"
              onClick={() => onMoveToWishlist(line)}
              aria-label={`Move to wishlist: ${product.name}`}
              className="inline-flex min-h-11 items-center text-[var(--color-green)] hover:underline"
            >
              Move to wishlist
            </button>
          )}
          <button
            type="button"
            onClick={() => onRemove(id)}
            aria-label={`Remove ${product.name} from bag`}
            className="inline-flex min-h-11 items-center text-[var(--color-error)] hover:underline"
          >
            Remove
          </button>
        </div>
      </div>
    </motion.article>
  );
}
