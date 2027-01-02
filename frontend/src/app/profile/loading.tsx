import { PageShell } from "@/components/ui/page-shell";
import { FormSkeleton } from "@/components/ui/skeleton";

export default function Loading() { return <PageShell><FormSkeleton label="Loading profile" /></PageShell>; }
