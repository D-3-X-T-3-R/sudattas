import Link from "next/link";
import { SUPPORT_EMAIL, SUPPORT_HOURS, SupportFaq } from "@/components/support-info";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { PageShell, SectionHeader } from "@/components/ui/page-shell";
import { textActionClass } from "@/components/ui/text-action";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("Contact & Order Support | Sudatta's Boutique", "Contact Sudatta's Designer Boutique for styling questions and order assistance. Find help with delivery, cancellations, refunds and your shopping experience.", "/contact");

const headingClass = "text-base font-semibold text-[var(--color-ink)]";
const textClass = "text-sm leading-relaxed text-[var(--color-muted)]";

export default function ContactSupportPage() {
  return (
    <PageShell>
      <SectionHeader
        headingAs="h1"
        title="Contact Us"
        description="Questions about an order, sizing or styling? We're happy to help."
        className="border-b-0 pb-5 lg:pb-6"
      />
      <Card className="max-w-4xl divide-y divide-[var(--color-line)] p-0 *:p-4 lg:*:p-6">
        <section className="lg:flex lg:items-center lg:justify-between lg:gap-8" aria-labelledby="contact-email">
          <div>
            <h2 id="contact-email" className={headingClass}>Email us</h2>
            <a href={`mailto:${SUPPORT_EMAIL}`} className={`${textActionClass} break-all`}>{SUPPORT_EMAIL}</a>
            <p className={textClass}>Add your order number or event date if you have one.</p>
            <p className={textClass}>{SUPPORT_HOURS}</p>
          </div>
          <Button asChild className="mt-4 w-full lg:mt-0 lg:w-auto lg:shrink-0">
            <a href={`mailto:${SUPPORT_EMAIL}`} data-button-press>Write to us</a>
          </Button>
        </section>
        <section className="lg:flex lg:items-center lg:justify-between lg:gap-8" aria-labelledby="contact-orders">
          <div>
            <h2 id="contact-orders" className={headingClass}>Already ordered?</h2>
            <p className={`mt-1 ${textClass}`}>Track, cancel or exchange an order from your profile. It&apos;s usually the quickest way.</p>
          </div>
          <Button asChild variant="outline" className="mt-4 w-full lg:mt-0 lg:w-auto lg:shrink-0">
            <Link href="/profile" data-button-press>Go to orders</Link>
          </Button>
        </section>
        <section aria-labelledby="contact-faq">
          <h2 id="contact-faq" className={headingClass}>Common questions</h2>
          <SupportFaq />
        </section>
      </Card>
    </PageShell>
  );
}
