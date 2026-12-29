import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

/** Decorative shapes only; announce the containing loading region once. */
export function Skeleton({ className }: { className?: string }) {
  return <span aria-hidden="true" className={cn("block rounded bg-[var(--color-line)]/60 motion-safe:animate-pulse", className)} />;
}

export function SkeletonRegion({ children, label = "Loading content", className }: {
  children: ReactNode; label?: string; className?: string;
}) {
  return <div role="status" aria-label={label} className={cn("w-full min-w-0", className)}>
    <span className="sr-only">{label}</span><div aria-hidden="true">{children}</div>
  </div>;
}

export function RowsSkeleton({ label = "Loading records", rows = 5, className }: {
  label?: string; rows?: number; className?: string;
}) {
  return <SkeletonRegion label={label} className={cn("py-4", className)}>
    <div className="divide-y divide-[var(--color-line)]">
      {Array.from({ length: rows }, (_, i) => <div key={i} className="flex min-w-0 items-center gap-4 py-4">
        <Skeleton className="h-10 w-10 shrink-0" />
        <div className="min-w-0 flex-1 space-y-2"><Skeleton className="h-4 w-3/4 max-w-64" /><Skeleton className="h-3 w-1/2 max-w-40" /></div>
        <Skeleton className="hidden h-4 w-1/5 lg:block" /><Skeleton className="h-6 w-14 shrink-0 rounded-full lg:w-20" />
      </div>)}
    </div>
  </SkeletonRegion>;
}

export function CardsSkeleton({ label = "Loading products", count = 6, className, imageClassName, actions = false }: {
  label?: string; count?: number; className?: string; imageClassName?: string; actions?: boolean;
}) {
  return <SkeletonRegion label={label}><div className={cn("grid grid-cols-2 gap-4 lg:gap-5 lg:grid-cols-3", className)}>
    {Array.from({ length: count }, (_, i) => <div key={i} className="min-w-0 overflow-hidden rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)]">
      <Skeleton className={cn("aspect-[2/3] w-full rounded-none", imageClassName)} />
      <div className="space-y-3 p-3 lg:p-4"><div className="flex justify-between gap-3"><Skeleton className="h-5 w-3/5" /><Skeleton className="h-4 w-1/4" /></div>
        {actions && <><Skeleton className="h-3 w-1/2" /><Skeleton className="h-9 w-full rounded-full" /></>}
      </div>
    </div>)}
  </div></SkeletonRegion>;
}

export function FormSkeleton({ label = "Loading details", className }: { label?: string; className?: string }) {
  return <SkeletonRegion label={label} className={cn("py-4", className)}><div className="space-y-5">
    <Skeleton className="h-6 w-2/3 max-w-80" /><div className="grid gap-5 lg:grid-cols-2">
      {Array.from({ length: 4 }, (_, i) => <div key={i} className="space-y-2"><Skeleton className="h-3 w-24" /><Skeleton className="h-11 w-full" /></div>)}
    </div><Skeleton className="h-11 w-32 rounded-[var(--radius-control)]" />
  </div></SkeletonRegion>;
}

export function ChartSkeleton({ label = "Loading chart" }: { label?: string }) {
  return <SkeletonRegion label={label} className="py-4">
    <div className="flex h-64 items-end gap-3 border-b border-l border-[var(--color-line)] p-4 md:h-80">
      {["h-1/3", "h-2/3", "h-1/2", "h-3/4", "h-2/5", "h-5/6"].map((height, i) => <Skeleton key={i} className={cn("min-w-0 flex-1 rounded-b-none", height)} />)}
    </div>
  </SkeletonRegion>;
}

export function DonutSkeleton() {
  return <SkeletonRegion label="Loading breakdown"><div className="space-y-4 py-4">
    <Skeleton className="mx-auto size-48 rounded-full border-[2rem] border-[var(--color-line)]/60 bg-transparent" />
    {[0, 1, 2].map(i => <Skeleton key={i} className="h-4 w-full" />)}
  </div></SkeletonRegion>;
}

export function StatsSkeleton({ count = 4, label = "Loading statistics", className }: {
  count?: number; label?: string; className?: string;
}) {
  return <SkeletonRegion label={label}><div className={cn("grid grid-cols-2 gap-4 lg:grid-cols-4", className)}>
    {Array.from({ length: count }, (_, i) => <div key={i} className="min-w-0 space-y-4 rounded-2xl border border-[var(--color-line)] p-5">
      <Skeleton className="h-3 w-3/4" /><Skeleton className="h-8 w-1/2" /><Skeleton className="h-3 w-2/3" />
    </div>)}
  </div></SkeletonRegion>;
}
