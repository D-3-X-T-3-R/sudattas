import Link from "next/link";
import { ShoppingBag } from "lucide-react";
import { Button } from "@/components/ui/button";

export function BagEmptyState() {
  return (
    <div className="storefront-state-panel storefront-state-offset mx-auto max-w-xl rounded-[var(--radius-lg)] border border-dashed border-[var(--color-line-strong)] bg-[var(--color-surface-soft)] text-center">
      <ShoppingBag size={32} strokeWidth={1.5} className="mx-auto text-[var(--color-gold)]" />
      <p className="mt-5 font-display text-[2rem] font-medium leading-[1.12] tracking-[-0.01em] text-[var(--color-ink)] lg:text-[2.4rem]">
        Your bag is empty
      </p>
      <p className="mt-3 text-sm leading-relaxed text-[var(--color-muted)]">
        Add your favorite pieces and they will appear here.
      </p>
      <Button asChild className="mt-6">
        <Link
          href="/"
        >
          Continue Shopping
        </Link>
      </Button>
    </div>
  );
}
