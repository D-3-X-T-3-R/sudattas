import { PageShell } from "@/components/ui/page-shell";
import { Section } from "@/components/ui/section";
import { CardsSkeleton, FormSkeleton, RowsSkeleton, Skeleton, SkeletonRegion, StatsSkeleton } from "@/components/ui/skeleton";

export function CatalogSectionSkeleton({ id, label = "Loading products", categories = false, featured = false }: {
  id?: string; label?: string; categories?: boolean; featured?: boolean;
}) {
  return <Section id={id} className="pb-10 lg:pb-16">
    <div aria-hidden="true" className="mb-6 flex justify-center"><Skeleton className="h-10 w-64 max-w-full" /></div>
    {categories || featured ? <div className={featured ? "mx-auto max-w-[1450px]" : id === "collections" ? "mx-auto max-w-[1300px]" : "mx-auto max-w-[1450px]"}>
      <CardsSkeleton label={label} count={featured ? 6 : 3}
        className={featured ? "lg:[&>div:nth-child(n+4)]:hidden" : "[&>div:last-child]:hidden lg:[&>div:last-child]:block"} />
    </div> : <div className="grid items-start gap-6 lg:grid-cols-[260px_minmax(0,1fr)]">
      <div aria-hidden="true" className="hidden space-y-5 lg:block"><Skeleton className="h-8 w-3/4" /><Skeleton className="h-72 w-full" /><Skeleton className="h-40 w-full" /></div>
      <CardsSkeleton label={label} />
    </div>}
  </Section>;
}

export function StorePageSkeleton() {
  return <PageShell as="div"><FormSkeleton label="Loading page" /><RowsSkeleton rows={3} /></PageShell>;
}

export function ProductPageSkeleton() {
  return <PageShell as="div"><SkeletonRegion label="Loading product">
    <Skeleton className="mb-6 h-3 w-40" /><div className="grid items-start gap-6 lg:grid-cols-2 lg:gap-12">
      <Skeleton className="pdp-photo-skeleton lg:aspect-[2/3] lg:w-full" /><div className="space-y-6">
        <Skeleton className="h-10 w-4/5" /><Skeleton className="h-6 w-28" /><Skeleton className="h-24 w-full" />
        <Skeleton className="h-12 w-full" /><Skeleton className="h-12 w-full rounded-full" />
      </div>
    </div>
  </SkeletonRegion></PageShell>;
}

export function BagSkeleton() {
  return <SkeletonRegion label="Loading bag"><Skeleton className="mb-5 h-10 w-40 max-w-full" />
    <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_24rem] lg:gap-8">
      <div className="divide-y divide-[var(--color-line)] rounded-[var(--radius-panel)] border border-[var(--color-line)]">
        {[0, 1].map(i => <div key={i} className="flex gap-3 p-4 lg:gap-6 lg:p-6">
          <Skeleton className="aspect-[2/3] w-22 shrink-0 lg:w-30" /><div className="min-w-0 flex-1 space-y-4"><Skeleton className="h-5 w-4/5" /><Skeleton className="h-4 w-1/2" /><Skeleton className="h-9 w-24" /></div>
        </div>)}
      </div>
      <div className="space-y-5 rounded-lg border border-[var(--color-line)] p-5"><Skeleton className="h-16 w-full" /><Skeleton className="h-11 w-full" /><Skeleton className="h-24 w-full" /><Skeleton className="h-12 w-full rounded-[var(--radius-control)]" /></div>
    </div>
  </SkeletonRegion>;
}

export function AdminPageSkeleton() {
  return <div className="mx-auto w-full max-w-[1280px] space-y-6"><StatsSkeleton /><RowsSkeleton label="Loading admin page" /></div>;
}
