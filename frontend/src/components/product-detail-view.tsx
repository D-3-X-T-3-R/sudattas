"use client";
import { productPath } from "@/lib/product-url";

import { useMemo, useState } from "react";
import Image from "next/image";
import { bypassProductImageOptimization } from "@/lib/product-image-policy";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { ShieldCheck } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Accordion } from "@/components/ui/accordion";
import { ScrollCarousel } from "@/components/ui/carousel";
import { Kicker, SectionHeading } from "@/components/ui/typography";
import { ProductCard } from "@/components/product-card";
import { ProductDispatch, ProductFactsPanel, ProductInTheBox } from "@/components/product-in-the-box";
import { ProductExchangePolicy } from "@/components/product-exchange-policy";
import { ProductPurchaseActions } from "@/components/product-purchase-actions";
import { ProductPhotoViewer } from "@/components/product-photo-viewer";
import { ProductCoverflow } from "@/components/product-coverflow";
// Reviews/ratings are disabled in the frontend for now (backend + component kept intact —
// see product-rating-widget.tsx — re-enable by uncommenting this import and its usage below).
// import { ProductRatingWidget } from "@/components/product-rating-widget";
import { formatProductPrice } from "@/lib/money";
import type { Product } from "@/lib/schemas";
import { cn } from "@/lib/utils";
import { popWishlistHeart, WishlistHeart } from "@/components/ui/wishlist-heart";
import { flyToIcon } from "@/lib/fly-to-icon";
import { orderLimitNote } from "@/lib/order-limit";
import { selectedVariantProduct } from "@/lib/variant-price";

const FALLBACK_SIZE_NAMES = ["Free Size", "XS", "S", "M", "L", "XL", "XXL", "3XL"];

type VariantStockRow = { sizeName: string; quantity: number };

function hasSizeSelector(product: Product): boolean {
  const stock = product.variantStock;
  if (!Array.isArray(stock) || stock.length === 0) return false;
  return !(stock.length === 1 && stock[0].sizeName.trim().toLowerCase() === "free size");
}

function getStockForSize(variantStock: VariantStockRow[], sizeName: string): number {
  return (
    variantStock.find((s) => s.sizeName.toLowerCase() === sizeName.toLowerCase())
      ?.quantity ?? 0
  );
}

function ProductGallery({
  images,
  productName,
  selectedImageIndex,
  setSelectedImageIndex,
}: {
  images: string[];
  productName: string;
  selectedImageIndex: number;
  setSelectedImageIndex: (value: number) => void;
}) {
  const [viewerOpen, setViewerOpen] = useState(false);
  return (
    <div className="grid grid-cols-1 gap-3 lg:sticky lg:top-[calc(var(--site-header-h)+1rem)] lg:grid-cols-[88px_minmax(0,1fr)] lg:gap-4">
      <div className="order-2 hidden gap-2.5 overflow-x-auto pb-1 lg:order-1 lg:flex lg:flex-col lg:overflow-visible">
        {images.map((src, i) => (
          <button
            key={i}
            type="button"
            onClick={() => setSelectedImageIndex(i)}
            aria-label={`View image ${i + 1} of ${images.length} for ${productName}`}
            className={cn(
              "relative aspect-[2/3] w-16 shrink-0 overflow-hidden rounded-[var(--radius-md)] border bg-[var(--color-surface-soft)] lg:w-full",
              selectedImageIndex === i
                ? "border-[var(--color-green)]"
                : "border-[var(--color-line)] hover:border-[var(--color-gold)]"
            )}
          >
            <Image
              src={src}
              alt={`${productName} view ${i + 1}`}
              width={88}
              height={132}
              className="absolute inset-0 h-full w-full object-cover"
              sizes="88px"
              unoptimized={bypassProductImageOptimization(src)}
            />
          </button>
        ))}
      </div>

      <div className="order-2 min-w-0" style={{ display: "flex", flexDirection: "column", gap: "0.5rem" }}>
      <ProductCoverflow images={images} productName={productName} selectedIndex={selectedImageIndex}
        onSelect={setSelectedImageIndex} onOpen={() => setViewerOpen(true)} />
      {images.length > 1 && <div className="flex justify-center gap-1 lg:hidden" aria-label="Choose product photo">
        {images.map((_, index) => <button key={index} type="button" aria-label={`Show photo ${index + 1}`}
          aria-pressed={selectedImageIndex === index} onClick={() => setSelectedImageIndex(index)}
          className="flex h-11 w-11 items-center justify-center rounded-full">
          <span className={cn("h-1.5 rounded-full transition-[width,background-color] duration-300 motion-reduce:transition-none", selectedImageIndex === index ? "w-5 bg-[var(--color-gold-dark)]" : "w-1.5 bg-[var(--color-line-strong)]")} />
        </button>)}
      </div>}
      </div>
      <ProductPhotoViewer images={images} selectedIndex={selectedImageIndex} onSelect={setSelectedImageIndex}
        name={productName} open={viewerOpen} onOpenChange={setViewerOpen} />
    </div>
  );
}

const helpLinkClass = "font-semibold text-[var(--color-ink)] underline";

function ProductDetails({ product }: { product: Product }) {
  const facts = [
    { label: "Material", value: product.fabric?.trim() },
    { label: "Occasion", value: product.occasion?.trim() },
  ].filter((fact) => fact.value);
  return (
    <div>
      {facts.length > 0 ? (
        <Accordion title="Product Details" defaultOpen>
          <dl className="grid gap-2">
            {facts.map(({ label, value }) => (
              <div key={label} className="flex justify-between gap-2">
                <dt>{label}</dt>
                <dd className="min-w-0 break-words text-right text-[var(--color-ink)]">{value}</dd>
              </div>
            ))}
          </dl>
        </Accordion>
      ) : null}

      {product.careInstructions?.trim() && (
        <Accordion title="Care Instructions">
          <p className="whitespace-pre-line leading-relaxed">{product.careInstructions.trim()}</p>
        </Accordion>
      )}

      <Accordion title="Delivery & Returns">
        <div className="space-y-2 leading-relaxed">
          <p>
            We ship within India. Delivery times and charges are confirmed at checkout for your pincode. See our{" "}
            <Link href="/shipping-policy" className={helpLinkClass}>Shipping Policy</Link>.
          </p>
          <p>
            We don&apos;t offer general returns. Eligible size exchanges and damaged or incorrect items are covered by{" "}
            <Link href="/returns-exchanges" className={helpLinkClass}>Returns &amp; Exchanges</Link>.
          </p>
        </div>
      </Accordion>

      <Accordion title="Need Help?">
        <p className="leading-relaxed">
          Check our <Link href="/size-fit-guide" className={helpLinkClass}>sizing advice</Link>, or{" "}
          <Link href="/contact" className={helpLinkClass}>contact us</Link> about this piece.
        </p>
      </Accordion>
    </div>
  );
}

export interface ProductDetailViewProps {
  product: Product;
  sizes?: { sizeId: string; sizeName: string }[];
  wished: boolean;
  onToggleWish: (p: Product) => void;
  onAddToCart: (p: Product, qty?: number, sizeName?: string | null) => Promise<boolean>;
  relatedProducts?: Product[];
  relatedWishlist?: Record<string, boolean>;
}

export function ProductDetailView({
  product,
  sizes: sizesFromApi = [],
  wished,
  onToggleWish,
  onAddToCart,
  relatedProducts = [],
  relatedWishlist = {},
}: ProductDetailViewProps) {
  const router = useRouter();
  const [selectedImageIndex, setSelectedImageIndex] = useState(0);
  const variantStock = product.variantStock ?? [];

  const allSizeNames = variantStock.length > 0
    ? [...new Set(variantStock.map((row) => row.sizeName))]
    : sizesFromApi.length > 0
      ? sizesFromApi.map((s) => s.sizeName)
      : FALLBACK_SIZE_NAMES;

  const sizeNames = hasSizeSelector(product)
    ? allSizeNames.filter((n) => n.trim().toLowerCase() !== "free size")
    : allSizeNames;

  const defaultSize =
    sizeNames.find((name) => getStockForSize(variantStock, name) > 0) ??
    sizeNames[0] ??
    null;

  const [selectedSize, setSelectedSize] = useState<string | null>(defaultSize);
  const [quantity, setQuantity] = useState(1);
  const pricedProduct = selectedVariantProduct(product, selectedSize);

  const inStock =
    selectedSize != null
      ? getStockForSize(variantStock, selectedSize)
      : variantStock[0]?.quantity ?? 999;
  const maxQuantity = Math.min(inStock, product.maxPerOrder ?? inStock);

  const safeQuantity = maxQuantity < 1 ? 1 : Math.min(Math.max(1, quantity), maxQuantity);

  const images = useMemo(() => {
    if (product.images?.length) return product.images;
    const list = [product.image];
    if (product.hoverImage && product.hoverImage !== product.image) {
      list.push(product.hoverImage);
    }
    return list.filter(Boolean).length ? list : [product.image || ""];
  }, [product]);


  return (
    <>
    <section className="grid gap-4 lg:grid-cols-[3fr_2fr] lg:items-start lg:gap-14">
      <ProductGallery
        images={images}
        productName={product.imageAlt || product.name}
        selectedImageIndex={selectedImageIndex}
        setSelectedImageIndex={setSelectedImageIndex}
      />

      <div className="lg:sticky lg:top-[calc(var(--site-header-h)+1rem)]">
        <div className="border-b border-[var(--color-line)] pb-6">
          <Kicker tone="accent">{product.collection}</Kicker>
          <h1 className="mt-2 font-sans text-[clamp(1.65rem,calc(1.39rem_+_1.16vw),2.5rem)] font-normal leading-[1.12] tracking-[-0.01em] text-[var(--color-green)]">
            {product.name}
          </h1>
          <p className="mt-2 font-sans text-[clamp(1.5rem,calc(1.423rem_+_0.341vw),1.75rem)] font-semibold text-[var(--color-green)] lg:mt-4">
            {formatProductPrice(pricedProduct)}
          </p>
          <p className="mt-3 text-sm leading-relaxed text-[var(--color-muted)]">{product.description}</p>
          {/* Reviews/ratings disabled in the frontend for now — see the import comment above. */}
          {/* <div className="mt-4">
            <ProductRatingWidget
              productId={product.id}
              initialAverage={product.rating}
              initialCount={product.reviews ?? 0}
            />
          </div> */}
        </div>

        <div className="space-y-6 border-b border-[var(--color-line)] py-6">
          {hasSizeSelector(product) ? (
            <div>
              <div className="flex items-center justify-between gap-2">
                <p className="text-sm font-semibold text-[var(--color-ink)]">Select size</p>
                <Link href="/size-fit-guide" className="inline-flex min-h-11 items-center text-xs font-semibold uppercase tracking-[0.12em] text-[var(--color-green)] hover:text-[var(--color-green-2)]">
                  Size &amp; Fit Guide
                </Link>
              </div>
              <div className="mt-3 flex flex-wrap gap-2">
                {sizeNames.map((sizeName) => {
                  const qty = getStockForSize(variantStock, sizeName);
                  const outOfStock = qty <= 0;
                  return (
                    <button
                      key={sizeName}
                      type="button"
                      disabled={outOfStock}
                      onClick={() => !outOfStock && setSelectedSize(sizeName)}
                      className={cn(
                        "min-h-11 min-w-[3rem] rounded-[var(--radius-md)] border px-3.5 py-2 text-sm font-medium transition-colors",
                        outOfStock && "cursor-not-allowed border-[var(--color-line)] bg-[var(--color-surface-soft)] text-[var(--color-muted)] line-through",
                        !outOfStock && selectedSize === sizeName && "border-[var(--color-green)] bg-[var(--color-green)] text-white",
                        !outOfStock && selectedSize !== sizeName && "border-[var(--color-line)] bg-[var(--color-surface)] text-[var(--color-ink)] hover:border-[var(--color-gold)]"
                      )}
                    >
                      {sizeName}
                    </button>
                  );
                })}
              </div>
            </div>
          ) : null}

          <div>
            <p className="text-sm font-semibold text-[var(--color-ink)]">Quantity</p>
            <div className="mt-3 inline-flex items-center rounded-[var(--radius-md)] border border-[var(--color-line)] bg-[var(--color-surface)] p-1">
              <button
                type="button"
                onClick={() => setQuantity((q) => Math.max(1, q - 1))}
                disabled={safeQuantity <= 1}
                className="h-11 w-11 rounded-[var(--radius-sm)] text-lg text-[var(--color-ink)] transition-colors hover:bg-[var(--color-surface-soft)] disabled:opacity-40 disabled:hover:bg-transparent"
                aria-label="Decrease quantity"
              >
                -
              </button>
              <span className="min-w-[2.2rem] text-center text-sm font-semibold text-[var(--color-ink)]">{safeQuantity}</span>
              <button
                type="button"
                onClick={() => setQuantity((q) => Math.min(maxQuantity, q + 1))}
                disabled={safeQuantity >= maxQuantity}
                className="h-11 w-11 rounded-[var(--radius-sm)] text-lg text-[var(--color-ink)] transition-colors hover:bg-[var(--color-surface-soft)] disabled:opacity-40 disabled:hover:bg-transparent"
                aria-label="Increase quantity"
              >
                +
              </button>
            </div>
            {product.maxPerOrder ? <p className="mt-2 text-sm text-[var(--color-muted)]">{orderLimitNote(product.maxPerOrder)}</p> : null}
          </div>
        </div>

        <ProductPurchaseActions>
          <Button variant="ghost" size="icon" onClick={(event) => {
            if (!wished) {
              popWishlistHeart(event.currentTarget);
              flyToIcon("wishlist", document.getElementById("pdp-main-image"), event.currentTarget);
            }
            onToggleWish(product);
          }} className="product-wishlist-action hover:bg-transparent" aria-pressed={wished}
            style={{ gridColumn: 1, gridRow: 1, justifySelf: "start", margin: 0 }}>
            <WishlistHeart wished={wished} />
            <span className="sr-only">{wished ? "Wishlisted" : "Add to Wishlist"}</span>
          </Button>
          <Button
            onClick={async (event) => {
              const button = event.currentTarget;
              if (await onAddToCart(product, safeQuantity, selectedSize)) flyToIcon("bag", document.getElementById("pdp-main-image"), button);
            }}
            disabled={maxQuantity < 1}
            className="product-bag-action w-full"
            style={{ gridColumn: 2, gridRow: 1, minWidth: 0 }}
          >
            ADD TO BAG
          </Button>
        </ProductPurchaseActions>

        <ProductFactsPanel>
          <ProductDispatch />
          <ProductInTheBox product={product} />
          <ProductExchangePolicy exchangeEligible={product.exchangeEligible} />
        </ProductFactsPanel>
        <p className="mt-4 flex items-center gap-2 text-xs text-[var(--color-muted)]">
          <ShieldCheck className="h-4 w-4 shrink-0 text-[var(--color-gold-text)]" strokeWidth={1.75} aria-hidden="true" />
          Secure checkout and protected payments
        </p>

        <div className="mt-4">
          <ProductDetails product={product} />
        </div>
      </div>
    </section>

    {relatedProducts.length > 0 ? (
      <div className="mt-16 border-t border-[var(--color-line)] pt-12 lg:mt-24 lg:pt-16">
        <Kicker tone="accent">Complete the Look</Kicker>
        <SectionHeading className="mt-2 text-2xl lg:text-4xl">
          Pair It With
        </SectionHeading>
        <ScrollCarousel className="mt-8">
          {relatedProducts.map((related) => (
            <ProductCard
              key={related.id}
              product={related}
              wished={!!relatedWishlist[related.id]}
              onToggleWish={onToggleWish}
              onQuickView={(p) => router.push(productPath(p))}
            />
          ))}
        </ScrollCarousel>
      </div>
    ) : null}
    <div aria-hidden="true" className="h-[calc(5rem+env(safe-area-inset-bottom))] lg:hidden" />
    </>
  );
}
