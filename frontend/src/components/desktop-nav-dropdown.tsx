"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { useEffect, useId, useRef, useState } from "react";
import Link from "next/link";
import { ArrowRight, ChevronDown } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { motion, useReducedMotion } from "framer-motion";
import { setPendingHomeMood } from "@/hooks/use-scroll-to";

export function DesktopNavDropdown({ kind, navigate }: {
  kind: "categories" | "moods";
  navigate: (id: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const reduceMotion = useReducedMotion();
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const panelId = useId();
  const label = kind === "categories" ? "Categories" : "Moods";
  const cancelClose = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
  };
  const close = () => { cancelClose(); setOpen(false); };
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Node && !root.current?.contains(event.target)) setOpen(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open]);
  const filters = useQuery({
    queryKey: ["storefront-menu-filters", "listed-only"],
    enabled: open,
    staleTime: 120_000,
    retry: 1,
    queryFn: async () => {
      const response = await fetch("/api/storefront-filters?listedOnly=1");
      const data = await response.json() as {
        categories: { categoryId: string; name: string }[];
        moods: { moodId: string; moodName: string }[];
        error?: string | null;
      };
      if (!response.ok || data.error) throw new Error(data.error || "Unable to load menu");
      return data;
    },
  });
  const itemClass = "relative block py-2 text-left text-[16px] leading-5 text-[var(--color-gold-on-green)] transition-colors hover:text-[var(--color-gold-soft)] after:absolute after:bottom-0 after:left-0 after:h-px after:w-0 after:bg-[var(--color-gold)] after:transition-all hover:after:w-full focus-visible:after:w-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--color-gold)] motion-reduce:transition-none motion-reduce:after:transition-none";
  return (
    <div ref={root} className="flex self-stretch items-center"
      onPointerEnter={(event) => { if (event.pointerType === "mouse") { cancelClose(); setOpen(true); } }}
      onPointerLeave={(event) => { if (event.pointerType !== "mouse") return; cancelClose(); timer.current = setTimeout(() => {
        if (!root.current?.contains(document.activeElement)) setOpen(false);
      }, 180); }}
      onFocus={cancelClose}
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) close(); }}
      onKeyDown={(event) => {
        if (event.key === "Escape") { event.preventDefault(); close(); trigger.current?.focus(); }
      }}
    >
      <button ref={trigger} type="button" aria-expanded={open} aria-controls={panelId}
        onClick={() => { cancelClose(); setOpen((value) => !value); }}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault(); setOpen(true);
            requestAnimationFrame(() => root.current?.querySelector<HTMLElement>("[data-dropdown-panel] a, [data-dropdown-panel] button")?.focus());
          }
        }}
        className="flex min-h-11 min-w-11 items-center justify-center gap-[0.25em] whitespace-nowrap px-[0.125em] py-[0.25em] text-[length:var(--header-nav-font)] font-semibold uppercase tracking-[0.1em] text-[var(--color-gold-on-green)] hover:text-[var(--color-gold-soft)]"
      >
        {label}<ChevronDown aria-hidden="true" className={`size-[calc(var(--header-icon-size)*0.65)] shrink-0 transition-transform duration-[400ms] ease-in-out motion-reduce:transition-none ${open ? "rotate-180" : "rotate-0"}`} />
      </button>
      <motion.div id={panelId} data-dropdown-panel inert={!open} aria-hidden={!open}
        initial={false}
        animate={{ height: open ? "auto" : 0, opacity: open ? 1 : 0 }}
        transition={{ duration: reduceMotion ? 0 : 0.4, ease: [0.22, 1, 0.36, 1] }}
        className={`absolute inset-x-0 top-full z-50 overflow-hidden bg-[var(--color-green-nav)] ${open ? "" : "pointer-events-none"}`}
      >
        {(open || filters.data) && <motion.div animate={{ y: open ? 0 : -12 }} transition={{ duration: reduceMotion ? 0 : 0.4 }} className="px-6 pb-4">
          <div aria-hidden="true" className="mx-3 h-px bg-[var(--color-gold)]/60" />
          <div className="flex max-h-[60vh] items-start gap-8 overflow-y-auto pt-3">
        <ul aria-label={label} className="flex min-w-0 flex-1 flex-wrap items-center gap-x-7 gap-y-2">
          {filters.isPending ? <li className="w-full max-w-lg"><RowsSkeleton label="Loading navigation" rows={2} className="[&_span[aria-hidden]]:bg-[var(--color-gold)]/25" /></li>
            : filters.isError ? <li><button type="button" className={itemClass} onClick={() => void filters.refetch()}>Could not load items. Retry</button></li>
            : kind === "categories" ? (filters.data?.categories ?? [])
              .filter((item) => item.name.trim() && !/^(itest|test|e2e|mock|seed)[_-]/i.test(item.name.trim()))
              .map((item) => <li key={item.categoryId}><Link className={itemClass} onClick={close} href={`/collections/${encodeURIComponent(item.name.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, ""))}`}>{item.name}</Link></li>)
            : (filters.data?.moods ?? []).map((item) => <li key={item.moodId}><button type="button" className={itemClass} onClick={() => { close(); setPendingHomeMood(item.moodId); navigate("shop"); }}>{item.moodName}</button></li>)}
        </ul>
          <button type="button" className={`${itemClass} ml-auto shrink-0 font-semibold`} onClick={() => { close(); navigate(kind === "categories" ? "category-collections" : "collections"); }}><span className="inline-flex items-center gap-2">View all {kind}<ArrowRight aria-hidden="true" className="size-[calc(var(--header-icon-size)*0.75)] shrink-0" /></span></button>
          </div>
        </motion.div>}
      </motion.div>
    </div>
  );
}
