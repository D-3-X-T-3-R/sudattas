import Link from "next/link";
import { ArrowLeftRight } from "lucide-react";

export function ProductExchangePolicy({ exchangeEligible }: { exchangeEligible?: boolean }) {
  return (
    <section aria-label="Exchanges" className="mt-4 border-l-2 border-[var(--color-gold)] bg-[var(--color-surface-soft)] px-3 py-3.5">
      <h2 className="flex items-center gap-2 text-xs font-normal uppercase tracking-[0.12em] text-[var(--color-muted)]">
        <ArrowLeftRight className="h-3.5 w-3.5 text-[var(--color-gold-text)]" aria-hidden="true" />
        Exchanges
      </h2>
      <p className="mt-1.5 text-sm text-[var(--color-ink)]">
        {exchangeEligible === true ? "Eligible for size exchange" : exchangeEligible === false ? "Not eligible for exchange or return" : "Contact us to confirm exchange eligibility"}
      </p>
      <p className="mt-2 text-xs leading-relaxed text-[var(--color-muted)]">
        {exchangeEligible === true && "Subject to available sizes and our exchange policy. "}
        <Link href={exchangeEligible === undefined ? "/contact" : "/returns-exchanges"} className="underline underline-offset-2">
          {exchangeEligible === undefined ? "Contact support" : "View exchange policy"}
        </Link>
      </p>
    </section>
  );
}
