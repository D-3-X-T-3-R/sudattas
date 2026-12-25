import { PageShell } from "@/components/ui/page-shell";
import { FormSkeleton } from "@/components/ui/skeleton";

export default function Loading() { return <PageShell containerClassName="py-6"><FormSkeleton label="Loading profile" /></PageShell>; }
