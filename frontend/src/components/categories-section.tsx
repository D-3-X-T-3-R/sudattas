"use client";

import { ResponsiveCardRow } from "@/components/ui/responsive-card-row";
import Image from "next/image";
import { AnimatePresence, motion } from "framer-motion";
import { ScrollReveal } from "@/components/scroll-reveal";
import { goTo } from "@/hooks/use-scroll-to";
import { SectionHeader } from "@/components/ui/page-shell";
import { COLLECTION_IMAGES } from "@/lib/seed-data";

type DisplayCollection = {
  key: string;
  blurb: string;
  thumbnailUrl?: string;
  isPlaceholder?: boolean;
};

const PLACEHOLDER_CATEGORIES: DisplayCollection[] = [
  { key: "Sarees", blurb: "Sarees", isPlaceholder: true },
  { key: "Kurtas & Sets", blurb: "Kurtas & Sets", isPlaceholder: true },
  { key: "Lehengas", blurb: "Lehengas", isPlaceholder: true },
];

const MIN_CATEGORY_TILES = 3;

export interface CategoriesSectionProps {
  categories: { categoryId: string; name: string; thumbnailUrl?: string }[];
  onPickCategory: (name: string) => void;
  reduceMotion?: boolean;
}

function CategoryCard({
  item,
  idx,
  onPickCategory,
  reduceMotion,
}: {
  item: DisplayCollection;
  idx: number;
  onPickCategory: (name: string) => void;
  reduceMotion: boolean;
}) {
  const imgSrc = item.thumbnailUrl || COLLECTION_IMAGES[idx % COLLECTION_IMAGES.length];

  return (
    <button
      type="button"
      onClick={() => {
        if (!item.isPlaceholder) onPickCategory(item.key);
        goTo("explore", reduceMotion);
      }}
      className="group h-full w-full [container-type:inline-size] overflow-hidden rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] text-left shadow-[var(--shadow-subtle)]"
    >
      <div className="relative aspect-[2/3] w-full overflow-hidden">
        <Image
          src={imgSrc}
          alt={item.key}
          width={800}
          height={1200}
          className="absolute inset-0 h-full w-full object-cover transition duration-500 ease-out group-hover:scale-[1.03]"
          sizes="(width < 64rem) 50vw, 33vw"
          loading="lazy"
        />
      </div>
      <div className="border-t border-[var(--color-line)] p-3.5 lg:p-4">
        <p className="min-h-[2.3em] line-clamp-2 break-words font-display text-[clamp(0.875rem,calc(0.25rem_+_7cqi),1.3rem)] leading-[1.15] text-[var(--color-ink)]">
          {item.blurb}
        </p>
      </div>
    </button>
  );
}

export function CategoriesSection({
  categories,
  onPickCategory,
  reduceMotion = false,
}: CategoriesSectionProps) {
  const realItems: DisplayCollection[] = categories.map((c) => ({
    key: c.name,
    blurb: c.name,
    thumbnailUrl: c.thumbnailUrl,
  }));

  const realKeys = new Set(realItems.map((item) => item.key));
  const availablePlaceholders = PLACEHOLDER_CATEGORIES.filter((p) => !realKeys.has(p.key));

  const items: DisplayCollection[] =
    realItems.length >= MIN_CATEGORY_TILES
      ? realItems
      : [
          ...realItems,
          ...availablePlaceholders.slice(0, MIN_CATEGORY_TILES - realItems.length),
        ];


  return (
    <section id="category-collections" className="bg-[var(--color-section-alt)] py-6 lg:py-10">
      <div className="mx-auto w-full max-w-[var(--container-max)] px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]">
        <ScrollReveal>
          <SectionHeader
            title="Shop By Category"
            centered
            className="pb-4 lg:pb-5"
          />
        </ScrollReveal>

        <ResponsiveCardRow itemCount={items.length} label="Categories" reduceMotion={reduceMotion} className="max-w-[1450px]">
          <AnimatePresence initial={false}>
            {items.map((item, idx) => (
              <motion.div
                key={item.key}
                initial={{ opacity: 0, y: 14 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 10 }}
                transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
              >
                <CategoryCard
                  item={item}
                  idx={idx}
                  onPickCategory={onPickCategory}
                  reduceMotion={reduceMotion}
                />
              </motion.div>
            ))}
          </AnimatePresence>
        </ResponsiveCardRow>
      </div>
    </section>
  );
}
