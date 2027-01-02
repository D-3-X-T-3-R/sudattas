import type { Metadata } from "next";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata: Metadata = {
  ...pageMetadata("Your Shopping Bag | Sudatta's Boutique", "Review the pieces saved in your shopping bag at Sudatta's Designer Boutique, check your selection and continue securely to delivery and payment.", "/bag"),
  robots: { index: false, follow: true },
};

export default function PrivatePageLayout({ children }: { children: React.ReactNode }) {
  return children;
}
