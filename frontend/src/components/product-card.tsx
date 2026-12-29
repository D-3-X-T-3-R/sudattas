"use client";
import { productPath } from "@/lib/product-url";

import Image from "next/image";
import { bypassProductImageOptimization } from "@/lib/product-image-policy";
import Link from "next/link";
import { useId } from "react";
import { Heart } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ProductStatusRibbon } from "@/components/product-status-ribbon";
import { formatProductPrice } from "@/lib/money";
import { productKnownStock } from "@/lib/product-stock";
import type { Product } from "@/lib/schemas";
import { cn } from "@/lib/utils";
import { flyToIcon } from "@/lib/fly-to-icon";
import { isDesktopViewport } from "@/lib/breakpoints";

const PLACEHOLDER_IMAGE =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='400' height='500' viewBox='0 0 400 500'%3E%3Crect fill='%23f0ede8' width='400' height='500'/%3E%3Ctext fill='%23999' font-family='sans-serif' font-size='14' x='50%25' y='50%25' dominant-baseline='middle' text-anchor='middle'%3ENo image%3C/text%3E%3C/svg%3E";

export interface ProductCardProps {
  product: Product;
  wished: boolean;
  onToggleWish: (p: Product) => void;
  onQuickView: (p: Product, origin: ProductTransitionOrigin) => void;
  featured?: boolean;
  transitionScope?: string;
}

export type ProductTransitionOrigin = {
  rect: { top: number; left: number; width: number; height: number };
  imageSrc: string;
  transitionKey: string;
};

export function ProductCard({
  product,
  wished,
  onToggleWish,
  onQuickView,
  featured = false,
  transitionScope = "products",
}: ProductCardProps) {
  const soldOut = productKnownStock(product) === 0;
  const stockLabelId = useId();
  const hasHoverImage = !!product.hoverImage && product.hoverImage !== product.image;
  const transitionKey = `${transitionScope}:${product.id}`;

  return (
    <article className={cn("group flex flex-col [container-type:inline-size]", featured && "h-full")}>
      <div className="relative overflow-hidden rounded-[var(--radius-md)] border border-[var(--color-line)] bg-[var(--color-surface-soft)]">
        <ProductStatusRibbon soldOut={soldOut} id={soldOut ? stockLabelId : undefined} />
        <Link
          href={productPath(product)}
          data-product-transition-key={transitionKey}
          onClick={(event) => {
            // Desktop uses the Link's normal route navigation. The shared-image
            // transition is intentionally limited to the mobile layout.
            if (isDesktopViewport() || event.defaultPrevented || event.button !== 0 ||
                event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
            event.preventDefault();
            const rect = event.currentTarget.getBoundingClientRect();
            onQuickView(product, {
              rect: { top: rect.top, left: rect.left, width: rect.width, height: rect.height },
              imageSrc: event.currentTarget.querySelector("img")?.currentSrc || product.image || PLACEHOLDER_IMAGE,
              transitionKey,
            });
          }}
          className="relative block w-full text-left aspect-[2/3]"
          aria-label={`View ${product.name}`}
          aria-describedby={soldOut ? stockLabelId : undefined}
        >
          <Image
            src={product.image || PLACEHOLDER_IMAGE}
            alt={product.imageAlt || product.name}
            width={800}
            height={1200}
            className={cn(
              "absolute inset-0 h-full w-full object-cover transition-[transform,opacity] duration-500 ease-out",
              hasHoverImage ? "group-hover:opacity-0" : "group-hover:scale-[1.04]"
            )}
            sizes="(width < 64rem) 50vw, min(33vw, 480px)"
            unoptimized={bypassProductImageOptimization(product.image)}
          />
          {hasHoverImage ? (
            <Image
              src={product.hoverImage!}
              alt={product.imageAlt || product.name}
              width={800}
              height={1200}
              className="absolute inset-0 h-full w-full object-cover opacity-0 transition-opacity duration-500 ease-out group-hover:opacity-100"
              sizes="(width < 64rem) 50vw, min(33vw, 480px)"
              unoptimized={bypassProductImageOptimization(product.hoverImage)}
            />
          ) : null}
        </Link>

        <Button data-destructive={wished}
          variant="outline"
          size="icon"
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            if (!wished) flyToIcon("wishlist", e.currentTarget.parentElement, e.currentTarget);
            onToggleWish(product);
          }}
          className="absolute right-3 top-3 border-white/50 bg-[var(--color-surface)]/85 backdrop-blur-sm hover:border-[var(--color-gold)]"
          aria-label={wished ? "Remove from wishlist" : "Add to wishlist"}
        >
          <Heart
            className={cn(
              "h-4 w-4",
              wished && "fill-[var(--color-error)] text-[var(--color-error)]"
            )}
          />
        </Button>

      </div>

      <div className="mt-3 flex flex-col items-start gap-1.5 lg:mt-4 lg:flex-row lg:justify-between lg:gap-3">
        <h3 className="min-w-0 break-words font-sans font-normal text-[clamp(1rem,calc(0.375rem_+_6cqi),1.25rem)] leading-snug text-[var(--color-green)] lg:flex-1">
          {product.name}
        </h3>
        <p className="shrink-0 whitespace-nowrap pt-0.5 font-sans text-[clamp(0.875rem,calc(0.375rem_+_4cqi),1rem)] font-semibold text-[var(--color-green)]">
          {formatProductPrice(product)}
        </p>
      </div>
    </article>
  );
}
