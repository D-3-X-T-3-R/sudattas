import type { Metadata } from "next";
import { siteUrl } from "@/lib/site-url";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";

/** Complete per-page metadata; social objects are replaced, not merged, by Next.js. */
export function pageMetadata(title: string, description: string, path: string, image?: string): Metadata {
  description = conciseDescription(description);
  const canonical = `${siteUrl()}${path}`;
  const images = [{ url: image || `${siteUrl()}${BRAND_LOGO_IMAGE.src}`, alt: title }];
  return {
    title,
    description,
    alternates: { canonical },
    openGraph: { title, description, url: canonical, type: "website", siteName: "Sudatta's Designer Boutique", images },
    twitter: { card: "summary_large_image", title, description, images },
  };
}

/** Keep previews concise, cutting at a word boundary rather than splitting words. */
export function conciseDescription(value: string): string {
  const text = value.replace(/\s+/g, " ").trim();
  if (text.length <= 160) return text;
  const prefix = text.slice(0, 157);
  return `${prefix.slice(0, prefix.lastIndexOf(" ")).replace(/[.,;:!?]$/, "")}…`;
}
