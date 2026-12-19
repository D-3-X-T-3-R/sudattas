"use client";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { fetchAdminProductPreview } from "@/lib/admin-product-preview";
import { ProductVariantDetails } from "./product-variant-details";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import type { ProductListRow, ProductImageListItem } from "@/lib/admin-queries";

function getImageUrl(img: ProductImageListItem | undefined): string {
  if (!img) return "";
  const raw = img as Record<string, unknown>;
  const u =
    (img.url as string | undefined) ??
    (img.thumbnailUrl as string | undefined) ??
    (raw.thumbnail_url as string | undefined) ??
    (raw.url as string | undefined) ??
    "";
  return typeof u === "string" && u.trim() !== "" ? u : "";
}

interface ProductPreviewDialogProps {
  product: ProductListRow | null;
  open: boolean;
  onClose: () => void;
  categoryNameById: Record<string, string>;
  getProductStatusLabel: (statusId?: string | null) => string;
}

function useProductPreview(product: ProductListRow | null, open: boolean) {
  return useQuery({
    queryKey: ["admin", "product-preview", product?.productId],
    queryFn: () => fetchAdminProductPreview(product!.productId),
    enabled: open && !!product,
    staleTime: 0,
    retry: false,
  });
}

export function ProductPreviewDialog({
  product: initialProduct,
  open,
  onClose,
  categoryNameById,
  getProductStatusLabel,
}: ProductPreviewDialogProps) {
  const preview = useProductPreview(initialProduct, open);
  const product = preview.data ?? initialProduct;
  const [selectedImageIndex, setSelectedImageIndex] = useState(0);
  const [touchStartX, setTouchStartX] = useState<number | null>(null);

  const imageUrls = useMemo(() => {
    if (!product) return [];
    return (product.images ?? [])
      .map((img) => {
        const u = getImageUrl(img);
        if (!u) return "";
        const sep = u.includes("?") ? "&" : "?";
        const id =
          (img as ProductImageListItem & { image_id?: string }).imageId ??
          (img as ProductImageListItem & { image_id?: string }).image_id ??
          "";
        return `${u}${sep}v=${id}`;
      })
      .filter((u) => !!u);
  }, [product]);

  if (!product) return null;

  const hasImages = imageUrls.length > 0;
  const activeImage = hasImages
    ? imageUrls[Math.min(selectedImageIndex, imageUrls.length - 1)]
    : null;

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent title="Product preview" className="flex max-h-[calc(100dvh-1rem)] flex-col sm:max-w-2xl" contentClassName="min-h-0 overflow-y-auto">
        <div className="grid min-w-0 grid-cols-1 items-start gap-4 sm:grid-cols-2">
          <div
            className="relative aspect-[2/3] max-h-[55dvh] w-full touch-pan-y overflow-hidden rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] sm:max-h-[70dvh]"
            onTouchStart={(e) => setTouchStartX(e.changedTouches[0]?.clientX ?? null)}
            onTouchEnd={(e) => {
              if (!hasImages || imageUrls.length <= 1 || touchStartX == null) return;
              const endX = e.changedTouches[0]?.clientX ?? touchStartX;
              const delta = endX - touchStartX;
              if (delta > 40) {
                setSelectedImageIndex((prev) =>
                  prev === 0 ? imageUrls.length - 1 : prev - 1
                );
              } else if (delta < -40) {
                setSelectedImageIndex((prev) =>
                  prev === imageUrls.length - 1 ? 0 : prev + 1
                );
              }
              setTouchStartX(null);
            }}
          >
            {activeImage ? (
              // eslint-disable-next-line @next/next/no-img-element
              <img
                src={activeImage}
                alt={product.name}
                className="h-full w-full object-contain"
              />
            ) : (
              <div className="flex h-full items-center justify-center text-sm text-[var(--color-muted)]">
                No image
              </div>
            )}
            {imageUrls.length > 1 && (
              <div className="pointer-events-none absolute inset-x-0 bottom-2 flex justify-center">
                <div className="rounded-full bg-black/40 px-2 py-0.5 text-[10px] text-white">
                  <AdminNumber value={selectedImageIndex + 1} /> / <AdminNumber value={imageUrls.length} />
                </div>
              </div>
            )}
          </div>
          <div className="min-w-0 space-y-3 break-words">
            <div>
              <h3 className="text-xl font-semibold text-[var(--color-ink)]">
                {product.name}
              </h3>
              <p className="mt-1 text-sm text-[var(--color-muted)]">Base price</p>
              <p className="text-lg font-medium text-[var(--color-ink)]"><AdminAmount paise={product.amountPaise} formatted={product.formatted} /></p>
            </div>
            {product.description ? (
              <p className="text-[15px] text-[var(--color-muted)]">{product.description}</p>
            ) : null}
            <div className="grid grid-cols-2 gap-x-4 gap-y-2.5 rounded-lg border border-[var(--color-line)] p-4 text-[15px]">
              <div>
                <p className="text-sm text-[var(--color-muted)]">Category</p>
                <p className="text-[var(--color-ink)]">{categoryNameById[product.categoryId ?? ""] ?? product.categoryId ?? "N/A"}</p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Stock</p>
                <p aria-label="Total stock" className="text-[var(--color-ink)]"><AdminNumber pending={preview.isPending} value={preview.data
                  ? (preview.data.variantStock ?? []).reduce((total, row) => total + row.quantity, 0)
                  : product.stockQuantity} /></p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Status</p>
                <p className="text-[var(--color-ink)]">{getProductStatusLabel(product.productStatusId)}</p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Fabric</p>
                <p className="text-[var(--color-ink)]">{product.fabric ?? "N/A"}</p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Weave</p>
                <p className="text-[var(--color-ink)]">{product.weave ?? "N/A"}</p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Occasion</p>
                <p className="text-[var(--color-ink)]">{product.occasion ?? "N/A"}</p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">Blouse piece</p>
                <p className="text-[var(--color-ink)]">
                  {product.hasBlousePiece == null ? "N/A" : product.hasBlousePiece ? "Yes" : "No"}
                </p>
              </div>
              <div>
                <p className="text-sm text-[var(--color-muted)]">SKU</p>
                <p className="text-[var(--color-ink)]">{product.sku ?? "N/A"}</p>
              </div>
              {product.careInstructions ? (
                <div className="col-span-2">
                  <p className="text-sm text-[var(--color-muted)]">Care instructions</p>
                  <p className="text-[var(--color-ink)]">{product.careInstructions}</p>
                </div>
              ) : null}
              <div className="col-span-2 border-t border-[var(--color-line)] pt-2.5 text-sm text-[var(--color-muted)]">
                Product #{product.productId} &middot; Slug: {product.slug ?? "N/A"}
              </div>
            </div>
            {imageUrls.length > 1 && (
              <div className="grid grid-cols-2 gap-2 pt-1">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="w-full"
                  onClick={() =>
                    setSelectedImageIndex((prev) =>
                      prev === 0 ? imageUrls.length - 1 : prev - 1
                    )
                  }
                >
                  Previous
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="w-full"
                  onClick={() =>
                    setSelectedImageIndex((prev) =>
                      prev === imageUrls.length - 1 ? 0 : prev + 1
                    )
                  }
                >
                  Next
                </Button>
              </div>
            )}
          </div>
        </div>
        {preview.isFetching && !preview.isPending && <p role="status" className="mt-4 text-sm text-[var(--color-muted)]">Refreshing variant details…</p>}
        <ProductVariantDetails product={preview.data} loading={preview.isPending} error={preview.isError}
          onRetry={() => { void preview.refetch(); }} />
      </DialogContent>
    </Dialog>
  );
}
