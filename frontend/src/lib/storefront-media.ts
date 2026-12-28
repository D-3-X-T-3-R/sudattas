import media from "./storefront-media.json";

export const MOBILE_BLOCK_PRINT_VIDEO = media["block-print-mobile"].src;
export const MOBILE_ATELIER_PLAYLIST = [media["atelier-1"].src, media["atelier-2"].src, media["atelier-3"].src];

export function storefrontVideoPoster(src: string) {
  const optimized = Object.values(media).find(video => video.src === src);
  return optimized?.poster ?? (src.startsWith("/videos/web/") ? src.replace(/\.mp4$/, ".webp") : undefined);
}
