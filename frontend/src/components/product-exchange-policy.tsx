import Link from "next/link";
import { ArrowLeftRight } from "lucide-react";
import { factHeadingClass, factIconClass, factTextClass } from "@/components/product-in-the-box";

export function ProductExchangePolicy({ exchangeEligible }: { exchangeEligible?: boolean }) {
  return (
    <section aria-label="Exchanges">
      <h2 className={factHeadingClass}><ArrowLeftRight className={factIconClass} aria-hidden="true" />Exchanges</h2>
      <p className={factTextClass}>
        <span>{exchangeEligible === true ? "Eligible for size exchange" : exchangeEligible === false ? "Not eligible for exchange or return" : "Contact us to confirm exchange eligibility"}</span>
        {" · "}
        <Link href={exchangeEligible === undefined ? "/contact" : "/returns-exchanges"} className="text-[var(--color-green)] underline underline-offset-2">
          {exchangeEligible === undefined ? "Contact support" : "View policy"}
        </Link>
      </p>
    </section>
  );
}
