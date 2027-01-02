import { publicEnv } from "@/lib/env/public";

/** Keep unknown origins on the existing direct-image path. */
export function bypassProductImageOptimization(src?: string): boolean {
  if (!src || src.startsWith("/") || src.startsWith("data:")) return false;
  try {
    const { protocol, hostname, pathname } = new URL(src);
    return protocol !== "https:" || /\.svg$/i.test(pathname) ||
      (hostname !== "images.unsplash.com" &&
       hostname !== "pub-0c27e99980dc4e98b13e90c4b24edd19.r2.dev" &&
       hostname !== publicEnv.NEXT_PUBLIC_IMAGE_HOST);
  } catch {
    return true;
  }
}
