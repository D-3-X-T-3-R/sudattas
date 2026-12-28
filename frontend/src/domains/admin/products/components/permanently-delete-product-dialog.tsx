"use client";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import type { ProductListRow } from "@/lib/admin-queries";

interface PermanentlyDeleteProductDialogProps {
  product: ProductListRow | null;
  isPending: boolean;
  error: string;
  onClose: () => void;
  onConfirm: () => void;
}

/**
 * The irreversible, second tier of product deletion (see Archive for the reversible one).
 * The backend refuses outright — with a clear message surfaced via `error` — if the product
 * has ever been ordered; that's the only real guardrail, so the copy here focuses on making
 * sure the admin means it, not on re-explaining that check.
 */
export function PermanentlyDeleteProductDialog({
  product,
  isPending,
  error,
  onClose,
  onConfirm,
}: PermanentlyDeleteProductDialogProps) {
  return (
    <Dialog open={!!product} onOpenChange={(open) => !open && !isPending && onClose()}>
      <DialogContent className="sm:max-w-md">
        <p className="text-[15px] leading-relaxed text-[var(--color-ink)]">
          Permanently delete <strong>{product?.name ?? ""}</strong>? This cannot be undone.
          It removes the product, its variants, inventory, cart lines, reviews, wishlist
          entries, and images (including from storage) for good. If it has ever been ordered,
          this will be refused; use Archive for that instead.
        </p>
        {error && (
          <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
            {error}
          </p>
        )}
        <div className="mt-5 flex flex-wrap justify-end gap-2">
          <Button variant="outline" onClick={onClose} disabled={isPending}>
            Cancel
          </Button>
          <Button data-destructive={true}
            variant="outline"
            className="border-[var(--color-error)] text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
            onClick={onConfirm}
            disabled={isPending}
          >
            {isPending ? "Deleting…" : "Permanently delete"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
