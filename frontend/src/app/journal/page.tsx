import type { Metadata } from "next";
import { pageMetadata } from "@/lib/page-metadata";
import { JournalPageContent } from "@/components/journal-page-content";

export const metadata: Metadata = pageMetadata("Journal | Sudatta's Designer Boutique", "Discover the people, textile craft and stories behind Sudatta's Designer Boutique. Explore our journal for a closer look at the journey behind our collections.", "/journal");

export default function JournalPage() {
  return <JournalPageContent />;
}
