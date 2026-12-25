import { PageShell } from "@/components/ui/page-shell";
import { CardsSkeleton } from "@/components/ui/skeleton";

export default function Loading() { return <PageShell containerClassName="py-6"><CardsSkeleton label="Loading saved favourites" count={4} className="lg:grid-cols-4" /></PageShell>; }
