"use client";

import Image from "next/image";
import { motion, useReducedMotion } from "framer-motion";
import { ArrowRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { HeroHeading, Kicker } from "@/components/ui/typography";
import { goTo } from "@/hooks/use-scroll-to";
import styles from "./hero-section.module.css";

export function HeroSection() {
  const reduce = useReducedMotion();

  return (
    <motion.section
      className="pt-4 lg:pt-6"
      initial={false}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: reduce ? 0 : 0.8, ease: [0.22, 1, 0.36, 1] }}
    >
      <div className={`${styles.canvas} mx-auto w-full max-w-[var(--container-max)] px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]`}>
        <div className={`${styles.card} grid overflow-hidden rounded-lg border border-[var(--color-line)] shadow-[var(--shadow-soft)]`}>

          {/* Left: forest-green brand panel */}
          <div className={`${styles.copy} bg-deep-feature relative order-2 flex min-w-0 flex-col justify-center gap-5 px-6 py-8 lg:px-10 lg:py-10 lg:order-1`}>
            <div className={`${styles.rule} ornament-rule ornament-rule--inverse w-28`}>
              <span className={`${styles.dot} h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--color-gold)]`} />
            </div>
            <Kicker tone="inverse" className={styles.kicker}>Sudatta&apos;s Designer Boutique</Kicker>
            <HeroHeading
              inverse
              typeface="playfair"
              className={`${styles.heading} max-w-md leading-[inherit]`}
            >
              <span>Heirloom</span>{" "}<span>weaves for</span>{" "}<span>the modern</span>{" "}<span>wardrobe</span>
            </HeroHeading>
            <div className={`${styles.actions} flex flex-wrap gap-3`}>
              <Button
                size="lg"
                onClick={() => goTo("shop")}
                className="h-auto min-h-12 max-w-full whitespace-normal rounded-full border-[var(--color-gold)] bg-[var(--color-gold-on-green)] py-3 text-center text-[var(--color-deep)] hover:border-[var(--color-gold-soft)] hover:bg-[var(--color-gold-soft)]"
              >
                Shop New Arrivals
              </Button>
              <Button
                variant="outline"
                size="lg"
                onClick={() => goTo("collections")}
                className="h-auto min-h-12 max-w-full whitespace-normal rounded-full border-white/30 bg-transparent py-3 text-center text-[var(--color-on-deep)] hover:border-white hover:bg-white/10 hover:text-white"
              >
                Explore Collections
                <ArrowRight className="h-4 w-4" />
              </Button>
            </div>
          </div>

          <div className="relative order-1 aspect-[4/3] lg:order-2 lg:aspect-auto">
            <Image
              src="/hero/hero_new.png"
              alt="Four models wearing Sudatta's handcrafted sarees in silk, cotton, and block-print weaves"
              width={1600}
              height={1200}
              priority
              quality={60}
              className={`${styles.photo} absolute inset-0 h-full w-full object-cover [object-position:center_117%]`}
              sizes="(width < 64rem) calc(100vw - 32px), min(calc(70vw - 24px), 1768px)"
            />
          </div>

        </div>
      </div>
    </motion.section>
  );
}
