import { cn } from "@/lib/utils";

export function ProductStatusRibbon({ soldOut, id }: { soldOut: boolean; id?: string }) {
  return (
    <span
      id={id}
      className={cn(
        "pointer-events-none absolute -left-9 top-7 flex w-36 -rotate-45 items-center justify-center whitespace-nowrap uppercase",
        soldOut
          ? "h-6 bg-[var(--color-ivory)] text-[11px] font-semibold tracking-[0.08em] text-[#623D50]"
          : "h-6 bg-[var(--color-gold-soft)] text-[11px] font-bold tracking-[0.12em] text-[var(--color-green)] [-webkit-text-stroke:0.2px_currentColor]"
      )}
    >
      {soldOut ? "Out of stock" : "New"}
    </span>
  );
}
