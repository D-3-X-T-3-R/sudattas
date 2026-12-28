"use client";

import { ProductCard, type ProductTransitionOrigin } from "@/components/product-card";
import type { Product } from "@/lib/schemas";
import { productKnownStock } from "@/lib/product-stock";
import { Button } from "@/components/ui/button";
import { Section } from "@/components/ui/section";
import { ScrollReveal } from "@/components/scroll-reveal";
import { SectionHeader } from "@/components/ui/page-shell";
import { ResponsiveCardRow } from "@/components/ui/responsive-card-row";

export interface ShopSectionProps {
  products: Product[];
  wishlist: Record<string, boolean>;
  onToggleWish: (p: Product) => void;
  onQuickView: (p: Product, origin: ProductTransitionOrigin) => void;
  onViewAll?: () => void;
}

export function ShopSection({
  products,
  wishlist,
  onToggleWish,
  onQuickView,
  onViewAll,
}: ShopSectionProps) {
  const preview = products.filter((product) => (productKnownStock(product) ?? 0) > 0).slice(0, 6);
  if (preview.length === 0) return null;

  return (
    <Section id="shop" compact className="relative z-0 bg-[var(--background)] pt-4 pb-10 lg:pt-6 lg:pb-14">
      <ScrollReveal>
        <SectionHeader
          title="Thoughtfully Designed , Beautifully Crafted"
          centered
          className="pb-4 lg:pb-5"
          action={
            <button
              type="button"
              onClick={onViewAll}
              className="inline-flex min-h-11 items-center text-[11px] font-semibold uppercase tracking-[0.16em] text-[var(--color-green)] hover:text-[var(--color-gold-text)]"
            >
              View All
            </button>
          }
        />
      </ScrollReveal>

      <ResponsiveCardRow itemCount={preview.length} label="Featured products" className="max-w-[1450px]" mobileGrid>
        {preview.map((p, i) => (
          <ScrollReveal key={p.id} delay={i * 0.05} className="min-w-0 snap-start">
            <ProductCard
              product={p}
              wished={!!wishlist[p.id]}
              onToggleWish={onToggleWish}
              onQuickView={onQuickView}
              transitionScope="shop"
            />
          </ScrollReveal>
        ))}
      </ResponsiveCardRow>

      <div className="mt-8 flex justify-center">
        <Button variant="outline" className="rounded-full px-8" onClick={onViewAll}>
          Shop the Collection
        </Button>
      </div>
    </Section>
  );
}
