"use client";

import type { LucideIcon } from "lucide-react";
import { ShieldCheck, BadgeCheck, MessageCircle } from "lucide-react";
import { cn } from "@/lib/utils";

export type TrustItem = {
  title: string;
  detail: string;
  icon?: LucideIcon;
};

const DEFAULT_ITEMS: TrustItem[] = [
  {
    title: "Premium Fabrics",
    detail: "Carefully sourced quality",
    icon: BadgeCheck,
  },
  {
    title: "Secure Checkout",
    detail: "Protected payment journey",
    icon: ShieldCheck,
  },
  {
    title: "Customer Care",
    detail: "Fast human assistance",
    icon: MessageCircle,
  },
];

export function TrustStrip({
  items = DEFAULT_ITEMS,
  className,
}: {
  items?: TrustItem[];
  className?: string;
}) {
  return (
    <section className={cn("border-t border-[var(--color-line)] py-5", className)}>
      <ul className="grid grid-cols-3 items-start gap-1 lg:flex lg:flex-wrap lg:justify-center lg:gap-x-20 lg:gap-y-5">
        {items.map((item) => {
          const Icon = item.icon ?? BadgeCheck;
          return (
            <li key={item.title} className="flex min-w-0 items-start justify-center text-center lg:justify-start lg:gap-2.5 lg:text-left">
              <Icon className="mt-0.5 hidden h-4 w-4 shrink-0 text-[var(--color-gold)] lg:block" strokeWidth={1.75} />
              <span className="min-w-0">
                <span className="flex flex-wrap items-center justify-center gap-1 text-[clamp(0.6875rem,calc(0.6rem_+_0.3vw),0.8125rem)] font-semibold uppercase text-[var(--color-ink)] lg:block lg:tracking-[0.16em]">
                  <Icon aria-hidden="true" className="h-2.5 w-2.5 shrink-0 text-[var(--color-gold)] lg:hidden" strokeWidth={1.75} />
                  {item.title}
                </span>
                <span className="mt-1 block whitespace-normal text-[clamp(0.6875rem,calc(0.6rem_+_0.3vw),0.8125rem)] leading-relaxed text-[var(--color-muted)]">{item.detail}</span>
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
