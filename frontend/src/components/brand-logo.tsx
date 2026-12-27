"use client";

import Image from "next/image";
import Link from "next/link";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { cn } from "@/lib/utils";

const logoMask = `url("${BRAND_LOGO_IMAGE.src}") center / 100% 100% no-repeat`;

export function BrandLogo({ className, footer = false }: { className?: string; footer?: boolean }) {
  return (
    <Link href="/" aria-label="Sudatta's home" className={footer ? className : cn("inline-flex min-h-11 items-center", className)}>
      <span className={footer ? "metallic-logo relative block w-72 max-w-full" : "metallic-logo relative block w-fit"}>
      <Image
        {...BRAND_LOGO_IMAGE}
        alt="Sudatta's Designer Boutique"
        unoptimized
        className={footer ? "h-auto w-full object-contain" : "h-[var(--header-logo-height,3rem)] w-auto object-contain"}
      />
        <span aria-hidden="true" className="brand-logo-shimmer"
          style={{
          position: "absolute",
          inset: 0,
          pointerEvents: "none",
          background: "linear-gradient(175deg, #966128 0%, #b88b2c 20%, #d3af37 34%, #fff0b5 46%, #efd27c 52%, #b7832e 64%, #d6aa47 80%, #f3dc8d 100%)",
          backgroundSize: "160% 180%",
          WebkitMask: logoMask,
          mask: logoMask,
        }} />
      </span>
    </Link>
  );
}

