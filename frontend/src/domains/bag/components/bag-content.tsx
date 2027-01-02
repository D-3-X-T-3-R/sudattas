import { AnimatePresence } from "framer-motion";
import type { CartLine } from "@/lib/schemas";
import { BagSelectionHeader } from "@/domains/bag/components/bag-selection-header";
import { BagLineCard } from "@/domains/bag/components/bag-line-card";
import { Card } from "@/components/ui/card";
import { flyToIcon, productPhoto } from "@/lib/fly-to-icon";
import { quantityInBag } from "@/lib/order-limit";

type CatalogSize = { sizeId: string; sizeName: string };

type BagContentProps = {
  cartLines: CartLine[];
  selectedLineIds: Set<string>;
  allSelected: boolean;
  catalogSizes: CatalogSize[];
  openSizeForId: string | null;
  reduceMotion: boolean;
  wishlist: Record<string, boolean>;
  onToggleAll: () => void;
  onToggleOne: (id: string) => void;
  onSetOpenSizeForId: (id: string | null) => void;
  onDecCart: (id: string) => void;
  onIncCart: (id: string) => void;
  onRemoveCart: (id: string) => Promise<void> | void;
  onToggleWish: (product: CartLine["product"]) => void;
  onAddToCart: (
    product: CartLine["product"],
    qty?: number,
    sizeName?: string | null
  ) => Promise<unknown> | void;
};

export function BagContent({
  cartLines,
  selectedLineIds,
  allSelected,
  catalogSizes,
  openSizeForId,
  reduceMotion,
  wishlist,
  onToggleAll,
  onToggleOne,
  onSetOpenSizeForId,
  onDecCart,
  onIncCart,
  onRemoveCart,
  onToggleWish,
  onAddToCart,
}: BagContentProps) {
  return (
    <Card className="min-w-0 p-0">
      {cartLines.length > 1 ? (
        <BagSelectionHeader
          allSelected={allSelected}
          selectedCount={selectedLineIds.size}
          totalCount={cartLines.length}
          onToggleAll={onToggleAll}
        />
      ) : null}

      <div className="divide-y divide-[var(--color-line)]">
        <AnimatePresence initial={false} mode="popLayout">
          {cartLines.map((line) => (
            <BagLineCard
              key={line.id}
              line={line}
              inBag={quantityInBag(cartLines, line.product.id)}
              catalogSizes={catalogSizes}
              isSelected={selectedLineIds.has(line.id)}
              isSizeMenuOpen={openSizeForId === line.id}
              reduceMotion={reduceMotion}
              onOpenSizeChange={(isOpen) => onSetOpenSizeForId(isOpen ? line.id : null)}
              onSelect={() => onToggleOne(line.id)}
              onDec={onDecCart}
              onInc={onIncCart}
              onRemove={onRemoveCart}
              onMoveToWishlist={async (currentLine) => {
                if (!wishlist[currentLine.product.id]) {
                  flyToIcon("wishlist", productPhoto(currentLine.product.id));
                  onToggleWish(currentLine.product);
                }
                await onRemoveCart(currentLine.id);
              }}
              onReplaceSize={async (currentLine, newSize) => {
                if (!newSize || newSize === currentLine.sizeName) return;
                await onRemoveCart(currentLine.id);
                await onAddToCart(currentLine.product, currentLine.qty, newSize);
              }}
            />
          ))}
        </AnimatePresence>
      </div>
    </Card>
  );
}
