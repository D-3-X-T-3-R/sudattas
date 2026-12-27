import type { Metadata } from "next";
import "./profile.css";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata: Metadata = {
  ...pageMetadata("Your Profile & Orders | Sudatta's Boutique", "Manage your Sudatta's Designer Boutique profile, delivery addresses and orders. Sign in to review purchases, shipment updates and support options.", "/profile"),
  robots: { index: false, follow: true },
};

export default function PrivatePageLayout({ children }: { children: React.ReactNode }) {
  return children;
}
