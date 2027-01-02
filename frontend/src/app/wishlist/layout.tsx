import type { Metadata } from "next";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata: Metadata = {
  ...pageMetadata("Saved Favourites | Sudatta's Designer Boutique", "Browse the pieces you have saved at Sudatta's Designer Boutique. Revisit your favourite designs and choose what to add to your shopping bag next.", "/wishlist"),
  robots: { index: false, follow: true },
};

export default function PrivatePageLayout({ children }: { children: React.ReactNode }) {
  return children;
}
