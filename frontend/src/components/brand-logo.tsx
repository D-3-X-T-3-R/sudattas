"use client";

import { getImageProps } from "next/image";
import Link from "next/link";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { cn } from "@/lib/utils";

export function BrandLogo({ className, footer = false }: { className?: string; footer?: boolean }) {
  const width = footer ? 288 : 192;
  const { props: imageProps } = getImageProps({
    ...BRAND_LOGO_IMAGE,
    width,
    height: Math.round(width * BRAND_LOGO_IMAGE.height / BRAND_LOGO_IMAGE.width),
    alt: "Sudatta's Designer Boutique",
    quality: 75,
  });
  // The image and shimmer mask share the same optimized density candidates.
  const sources = imageProps.srcSet?.split(",").map(candidate => {
    const [url, density] = candidate.trim().split(/\s+/);
    return `url("${url}") ${density}`;
  }).join(", ");
  const logoMask = `${sources ? `image-set(${sources})` : `url("${imageProps.src}")`} center / 100% 100% no-repeat`;
  return (
    <Link href="/" aria-label="Sudatta's home" className={footer ? className : cn("inline-flex min-h-11 items-center", className)}>
      <span className={footer ? "metallic-logo relative block w-72 max-w-full" : "metallic-logo relative block w-fit"}>
      {/* getImageProps retains Next image optimization while exposing candidates to the mask. */}
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        {...imageProps}
        alt={imageProps.alt}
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

