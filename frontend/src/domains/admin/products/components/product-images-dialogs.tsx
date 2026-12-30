"use client";
/* eslint-disable @next/next/no-img-element */

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";
import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import type { ProductImageListItem } from "@/lib/admin-queries";
import type { Dispatch, SetStateAction } from "react";

export type AdminReorderableImage =
  | { type: "existing"; image: ProductImageListItem }
  | { type: "new"; file: File; previewUrl: string };

function movePhoto<T>(items: T[], from: number, to: number): T[] {
  if (from < 0 || from >= items.length || to < 0 || to >= items.length || from === to) return items;
  const next = [...items];
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}

type PhotoDrag = {
  pointerId: number;
  from: number;
  x: number;
  y: number;
  scrollTop: number;
  phone: boolean;
};

type PhotoSlot = { left: number; top: number; width: number; height: number };

function SortablePhotos({ photos, onMove, getImageUrl }: {
  photos: AdminReorderableImage[];
  onMove: (from: number, to: number) => void;
  getImageUrl: (image: ProductImageListItem) => string;
}) {
  const grid = useRef<HTMLDivElement>(null);
  const gesture = useRef<PhotoDrag | null>(null);
  const firstPositions = useRef<Map<HTMLElement, DOMRect> | null>(null);
  const animations = useRef(new Map<HTMLElement, Animation>());
  const [preview, setPreview] = useState<{
    from: number;
    to: number;
    dx: number;
    dy: number;
    slots?: PhotoSlot[];
  } | null>(null);
  const canReorder = photos.length > 1;
  const Tile = canReorder ? "button" : "div";

  useLayoutEffect(() => {
    const first = firstPositions.current;
    if (!first) return;
    firstPositions.current = null;

    for (const [tile, start] of first) {
      animations.current.get(tile)?.cancel();
      animations.current.delete(tile);
      if (!tile.isConnected) continue;
      const end = tile.getBoundingClientRect();
      const dx = start.left - end.left;
      const dy = start.top - end.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;

      // Keep the FLIP offset separate from the tile's drag and preview transforms.
      const animation = tile.animate(
        [{ translate: `${dx}px ${dy}px` }, { translate: "0px 0px" }],
        { duration: 220, easing: "cubic-bezier(0.2, 0.75, 0.25, 1)" }
      );
      animations.current.set(tile, animation);
      animation.onfinish = () => {
        if (animations.current.get(tile) === animation) animations.current.delete(tile);
      };
    }
  });

  function capturePhotoPositions(container: HTMLDivElement, skipIndex?: number) {
    if (!container.animate || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    firstPositions.current = new Map(
      Array.from(container.querySelectorAll<HTMLElement>("[data-photo-index]"))
        .filter((tile) => Number(tile.dataset.photoIndex) !== skipIndex)
        .map((tile) => [tile, tile.getBoundingClientRect()])
    );
  }

  function startDrag(event: PointerEvent<HTMLElement>, from: number) {
    if (!canReorder || event.button !== 0 || !event.isPrimary || !grid.current) return;
    grid.current.setPointerCapture?.(event.pointerId);
    gesture.current = {
      pointerId: event.pointerId,
      from,
      x: event.clientX,
      y: event.clientY,
      scrollTop: grid.current.scrollTop,
      phone: event.pointerType === "touch" && window.matchMedia?.("(max-width: 1023px)").matches === true,
    };
  }

  function readSlots(container: HTMLDivElement): PhotoSlot[] {
    return Array.from(container.querySelectorAll<HTMLElement>("[data-photo-index]"), (tile) => ({
      left: tile.offsetLeft,
      top: tile.offsetTop,
      width: tile.offsetWidth,
      height: tile.offsetHeight,
    }));
  }

  function dropIndex(event: PointerEvent<HTMLDivElement>, slots?: PhotoSlot[]) {
    if (slots) {
      const container = event.currentTarget;
      const bounds = container.getBoundingClientRect();
      if (event.clientX < bounds.left || event.clientX >= bounds.right ||
          event.clientY < bounds.top || event.clientY >= bounds.bottom) return null;

      // Hit test the stationary grid slots while the tiles are moving.
      const x = event.clientX - bounds.left + container.scrollLeft;
      const y = event.clientY - bounds.top + container.scrollTop;
      const index = slots.findIndex((slot) =>
        x >= slot.left && x < slot.left + slot.width &&
        y >= slot.top && y < slot.top + slot.height
      );
      return index === -1 ? null : index;
    }

    const tile = document.elementFromPoint?.(event.clientX, event.clientY)?.closest<HTMLElement>("[data-photo-index]");
    return tile && event.currentTarget.contains(tile) ? Number(tile.dataset.photoIndex) : null;
  }

  function moveDrag(event: PointerEvent<HTMLDivElement>) {
    const drag = gesture.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    if (!preview && Math.hypot(dx, dy) < 5) return;
    const bounds = event.currentTarget.getBoundingClientRect();
    if (event.clientY < bounds.top + 28) event.currentTarget.scrollTop -= 12;
    else if (event.clientY > bounds.bottom - 28) event.currentTarget.scrollTop += 12;
    const slots = drag.phone ? readSlots(event.currentTarget) : undefined;
    const to = dropIndex(event, slots) ?? drag.from;
    if (drag.phone && to !== (preview?.to ?? drag.from)) {
      capturePhotoPositions(event.currentTarget, drag.from);
    }
    setPreview({ from: drag.from, to, dx, dy: dy + event.currentTarget.scrollTop - drag.scrollTop, slots });
  }

  function finishDrag(event: PointerEvent<HTMLDivElement>, drop: boolean) {
    const drag = gesture.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    const slots = drag.phone ? readSlots(event.currentTarget) : undefined;
    const to = drop && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) >= 5 ? dropIndex(event, slots) : null;
    if (drag.phone && preview) capturePhotoPositions(event.currentTarget);
    gesture.current = null;
    setPreview(null);
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    if (to !== null) onMove(drag.from, to);
  }

  return (
    <div ref={grid} data-no-back-swipe data-no-elastic-scroll className="relative grid max-h-[60dvh] grid-cols-2 gap-2 overflow-y-auto p-1 min-[360px]:grid-cols-3"
      onPointerMove={moveDrag} onPointerUp={(event) => finishDrag(event, true)}
      onPointerCancel={(event) => finishDrag(event, false)} onLostPointerCapture={(event) => finishDrag(event, false)}>
      {photos.map((item, index) => {
        const lifted = preview?.from === index ? preview : null;
        const isTarget = !preview?.slots && preview?.to === index && preview.from !== index;
        let transform = lifted ? `translate(${lifted.dx}px, ${lifted.dy}px)` : undefined;
        if (preview?.slots && !lifted) {
          const { from, to, slots } = preview;
          const destination = from < index && index <= to ? index - 1
            : to <= index && index < from ? index + 1 : index;
          if (destination !== index) {
            transform = `translate(${slots[destination].left - slots[index].left}px, ${slots[destination].top - slots[index].top}px)`;
          }
        }
        return (
          <Tile key={item.type === "existing" ? item.image.imageId ?? item.image.url ?? index : item.previewUrl}
            type={canReorder ? "button" : undefined}
            aria-label={canReorder ? `Drag photo ${index + 1} to reorder` : undefined}
            data-photo-index={index}
            onPointerDown={(event) => startDrag(event, index)}
            onKeyDown={(event) => {
              if (!canReorder || (event.key !== "ArrowLeft" && event.key !== "ArrowRight")) return;
              event.preventDefault();
              onMove(index, index + (event.key === "ArrowLeft" ? -1 : 1));
            }}
            className={cn(
              "relative aspect-[2/3] select-none overflow-hidden rounded border border-[var(--color-line)] bg-[var(--color-ivory)] text-left",
              canReorder && "touch-none cursor-grab focus-visible:ring-2 focus-visible:ring-[var(--color-green)]",
              lifted && "pointer-events-none z-10 opacity-75 shadow-lg",
              isTarget && "ring-2 ring-[var(--color-green)]",
            )}
            style={canReorder ? { transform, transitionProperty: "none" } : undefined}>
            <img src={item.type === "existing" ? getImageUrl(item.image) : item.previewUrl} alt="" draggable={false}
              className="pointer-events-none h-full w-full object-cover" />
            <span className="absolute inset-x-0 bottom-0 bg-black/50 px-1 py-0.5 text-xs text-white">{item.type === "existing" ? "Existing" : "New"}</span>
            {index === 0 && <span className="absolute left-1 top-1 rounded-full bg-[var(--color-ink)] px-2 py-0.5 text-xs font-medium text-white">Thumbnail</span>}
          </Tile>
        );
      })}
    </div>
  );
}

type ProductImagesDialogsProps = {
  imageDialogOpen: boolean;
  setImageDialogOpen: (open: boolean) => void;
  /** Closes the review without keeping the photos that were just picked. */
  onCancelReview: () => void;
  reorderImagesOpen: boolean;
  setReorderImagesOpen: (open: boolean) => void;
  existingProductImages: ProductImageListItem[];
  imagePreviews: string[];
  imageFiles: File[];
  reviewImagesList: AdminReorderableImage[];
  setReviewImagesList: Dispatch<SetStateAction<AdminReorderableImage[]>>;
  setImageFiles: Dispatch<SetStateAction<File[]>>;
  setOrderedProductImages: Dispatch<SetStateAction<AdminReorderableImage[] | null>>;
  setExistingProductImages: Dispatch<SetStateAction<ProductImageListItem[]>>;
  reorderableImages: AdminReorderableImage[];
  setReorderableImages: Dispatch<SetStateAction<AdminReorderableImage[]>>;
  productImagesLoadKey: string;
  getImageUrlWithCacheBuster: (img: ProductImageListItem | undefined, loadKey?: string) => string;
};

function buildCombinedList(
  existingProductImages: ProductImageListItem[],
  imagePreviews: string[],
  imageFiles: File[]
): AdminReorderableImage[] {
  return [
    ...existingProductImages.map((image) => ({ type: "existing" as const, image })),
    ...imagePreviews.map((url, i) => ({ type: "new" as const, file: imageFiles[i], previewUrl: url })),
  ];
}

function applyConfirmedOrder(
  list: AdminReorderableImage[],
  setOrderedProductImages: Dispatch<SetStateAction<AdminReorderableImage[] | null>>,
  setExistingProductImages: Dispatch<SetStateAction<ProductImageListItem[]>>,
  setImageFiles: Dispatch<SetStateAction<File[]>>
) {
  setOrderedProductImages(list);
  setExistingProductImages(
    list
      .filter((x): x is { type: "existing"; image: ProductImageListItem } => x.type === "existing")
      .map((x) => x.image)
  );
  setImageFiles(
    list
      .filter((x): x is { type: "new"; file: File; previewUrl: string } => x.type === "new")
      .map((x) => x.file)
  );
}

function ReviewImagesDialog(props: ProductImagesDialogsProps) {
  const {
    imageDialogOpen,
    setImageDialogOpen,
    onCancelReview,
    existingProductImages,
    imagePreviews,
    imageFiles,
    reviewImagesList,
    setReviewImagesList,
    setImageFiles,
    setOrderedProductImages,
    setExistingProductImages,
    getImageUrlWithCacheBuster,
  } = props;

  const reviewList = reviewImagesList.length > 0 ? reviewImagesList : buildCombinedList(existingProductImages, imagePreviews, imageFiles);

  return (
    <Dialog open={imageDialogOpen} onOpenChange={(open) => { if (!open) onCancelReview(); }}>
      <DialogContent title="Review images" className="flex max-h-[calc(100dvh-1rem)] flex-col" contentClassName="min-h-0 overflow-y-auto" showClose onEscapeKeyDown={onCancelReview} onPointerDownOutside={onCancelReview}>
        <div className="space-y-4 text-sm text-[var(--color-muted)]">
          <p className="font-medium text-[var(--color-ink)]">Drag photos to change their order. The first photo is the thumbnail.</p>
          {reviewList.length > 0 && (
            <SortablePhotos photos={reviewList} getImageUrl={getImageUrlWithCacheBuster}
              onMove={(from, to) => setReviewImagesList((prev) => movePhoto(prev.length ? prev : reviewList, from, to))} />
          )}
          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" variant="outline" className="border-[var(--color-line)]" onClick={onCancelReview}>Cancel</Button>
            <Button
              type="button"
              className="bg-[var(--color-ink)] text-white hover:bg-[var(--color-ink)]/90"
              onClick={() => {
                if (reviewList.length > 0) {
                  applyConfirmedOrder(reviewList, setOrderedProductImages, setExistingProductImages, setImageFiles);
                }
                setImageDialogOpen(false);
              }}
            >
              Confirm
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function ReorderImagesDialog(props: ProductImagesDialogsProps) {
  const {
    reorderImagesOpen,
    setReorderImagesOpen,
    reorderableImages,
    setReorderableImages,
    setOrderedProductImages,
    setExistingProductImages,
    setImageFiles,
    productImagesLoadKey,
    getImageUrlWithCacheBuster,
  } = props;

  return (
    <Dialog open={reorderImagesOpen} onOpenChange={setReorderImagesOpen}>
      <DialogContent title="Reorder product images" className="flex max-h-[calc(100dvh-1rem)] flex-col" contentClassName="min-h-0 overflow-y-auto" showClose onEscapeKeyDown={() => setReorderImagesOpen(false)} onPointerDownOutside={() => setReorderImagesOpen(false)}>
        <p className="mb-3 text-sm text-[var(--color-muted)]">Drag photos to change their order. The first photo is the thumbnail.</p>
        <SortablePhotos photos={reorderableImages} getImageUrl={(image) => getImageUrlWithCacheBuster(image, productImagesLoadKey)}
          onMove={(from, to) => setReorderableImages((prev) => movePhoto(prev, from, to))} />
        <div className="mt-4 flex justify-end gap-2">
          <Button type="button" variant="outline" className="border-[var(--color-line)]" onClick={() => setReorderImagesOpen(false)}>Cancel</Button>
          <Button
            type="button"
            className="bg-[var(--color-ink)] text-white hover:bg-[var(--color-ink)]/90"
            onClick={() => {
              applyConfirmedOrder(reorderableImages, setOrderedProductImages, setExistingProductImages, setImageFiles);
              setReorderImagesOpen(false);
            }}
          >
            Apply order
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

export function ProductImagesDialogs(props: ProductImagesDialogsProps) {
  return (
    <>
      <ReviewImagesDialog {...props} />
      <ReorderImagesDialog {...props} />
    </>
  );
}


