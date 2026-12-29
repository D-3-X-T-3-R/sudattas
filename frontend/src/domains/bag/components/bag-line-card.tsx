import Link from "next/link";
import { productPath } from "@/lib/product-url";
import { motion } from "framer-motion";
import type { CartLine, Product } from "@/lib/schemas";
import { cn } from "@/lib/utils";
import { formatInrFromPaise } from "@/lib/money";
import { BagSizeDropdown } from "@/domains/bag/components/bag-size-dropdown";
import { CheckIcon, HeartIcon, TrashIcon, buildSizeOptions, stockProblem } from "@/domains/bag/components/bag-shared";

type CatalogSize = { sizeId: string; sizeName: string };

type BagLineCardProps = {
  line: CartLine;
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
  const problem = stockProblem(line);
  const descriptor = [product.collection, product.fabric]
    .map((value) => value?.trim())
    .filter(Boolean)
    .join(" | ");

  return (
    <motion.article
      layout
      initial={reduceMotion ? false : { opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      exit={reduceMotion ? { opacity: 0 } : { opacity: 0, y: 8 }}
      transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
      className={cn(
        "relative rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-2.5 pt-14 shadow-[var(--shadow-subtle)] lg:p-4",
        isSizeMenuOpen ? "z-20 overflow-visible" : "z-0 overflow-hidden"
      )}
    >
      <div className="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-3 lg:grid-cols-[140px_minmax(0,1fr)] lg:gap-4 lg:pr-12">
        <Link
          data-product-photo={product.id}
          href={productPath(product)}
          className="block aspect-[2/3] w-full overflow-hidden rounded-[var(--radius-md)] border border-[var(--color-line)] bg-[var(--color-surface-soft)]"
        >
          {product.image ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img src={product.image} alt={product.name} className="h-full w-full object-cover" />
          ) : (
            <div className="aspect-[2/3] w-full" />
          )}
        </Link>

        <div className="min-w-0">
          <div className="lg:flex lg:items-start lg:justify-between lg:gap-3">
            <div className="min-w-0">
              <Link href={productPath(product)}>
                <p className="line-clamp-2 font-sans font-normal text-[clamp(1.08rem,calc(0.951rem_+_0.572vw),1.5rem)] leading-[1.12] text-[var(--color-green)]">
                  {product.name}
                </p>
              </Link>
              {descriptor ? (
                <p className="mt-1 line-clamp-1 text-xs font-semibold uppercase tracking-[0.16em] text-[var(--color-muted)] lg:tracking-[0.18em]">
                  {descriptor}
                </p>
              ) : null}
            </div>
            <p className="mt-2 font-sans text-[clamp(1rem,calc(0.923rem_+_0.342vw),1.25rem)] font-semibold leading-tight text-[var(--color-green)] lg:mt-0 lg:shrink-0">
              {formatInrFromPaise(qty * (product.pricePaise ?? Math.round(product.price * 100)))}
            </p>
          </div>

          {problem ? (
            <p className="mt-2 text-sm font-semibold text-[var(--color-error)]">{problem}</p>
          ) : null}

          <div className="mt-2 flex flex-wrap items-center gap-2 lg:mt-4">
            {options.length > 0 ? (
              <BagSizeDropdown
                options={options}
                sizeName={sizeName}
                hasCurrent={hasCurrent}
                onOpenChange={onOpenSizeChange}
                onSelectSize={(newSize) => onReplaceSize(line, newSize)}
              />
            ) : null}

            <div className="inline-flex items-center rounded-[var(--radius-md)] border border-[var(--color-line)] bg-[var(--color-surface)] p-1">
              <button
                type="button"
                onClick={() => onDec(id)}
                aria-label={`Decrease quantity for ${product.name}`}
                className="h-11 w-11 rounded-sm text-base text-[var(--color-ink)] lg:text-lg"
              >
                -
              </button>
              <span className="min-w-[2rem] text-center text-sm font-semibold text-[var(--color-ink)]">{qty}</span>
              <button
                type="button"
                onClick={() => onInc(id)}
                aria-label={`Increase quantity for ${product.name}`}
                className="h-11 w-11 rounded-sm text-base text-[var(--color-ink)] lg:text-lg"
              >
                +
              </button>
            </div>
          </div>
        </div>
      </div>

      <div className="mt-3 grid grid-cols-2 divide-x divide-[var(--color-line)] border-t border-[var(--color-line)] pt-2 lg:ml-[156px] lg:flex lg:items-center lg:gap-4 lg:divide-x-0 lg:pt-3">
        <button data-destructive={true}
          type="button"
          onClick={() => onRemove(id)}
          aria-label={`Remove ${product.name} from bag`}
          className="inline-flex min-h-11 items-center justify-center gap-1.5 text-xs font-semibold uppercase tracking-[0.14em] text-[var(--color-error)] hover:opacity-80 lg:justify-start"
        >
          <TrashIcon className="h-3.5 w-3.5 lg:h-4 lg:w-4" />
          Remove
        </button>
        <button
          type="button"
          onClick={() => onMoveToWishlist(line)}
          aria-label={`Move to wishlist: ${product.name}`}
          className="inline-flex min-h-11 items-center justify-center gap-1.5 pl-2 text-xs font-semibold uppercase tracking-[0.14em] text-[var(--color-green)] hover:text-[var(--color-green-2)] lg:justify-start lg:pl-0"
        >
          <HeartIcon className="h-3.5 w-3.5 lg:h-4 lg:w-4" />
          Move To Wishlist
        </button>
      </div>

      <button
        type="button"
        onClick={onSelect}
        disabled={!!problem}
        aria-label={problem ? `${product.name} can't be selected: ${problem}` : `Select ${product.name}`}
        aria-pressed={isSelected}
        className={cn(
          "absolute right-2 top-2 z-10 flex h-11 w-11 items-center justify-center rounded-[var(--radius-sm)] border shadow-[0_2px_8px_rgba(45,42,38,0.08)] lg:left-auto lg:right-4 lg:top-4",
          isSelected
            ? "border-[var(--color-green)] bg-[var(--color-green)] text-white"
            : "border-[var(--color-line-strong)] bg-[var(--color-surface)] text-transparent",
          problem && "cursor-not-allowed opacity-50"
        )}
      >
        <CheckIcon className="h-3.5 w-3.5" />
      </button>
    </motion.article>
  );
}
