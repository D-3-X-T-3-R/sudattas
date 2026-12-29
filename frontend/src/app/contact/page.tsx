import Link from "next/link";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("Contact & Order Support | Sudatta's Boutique", "Contact Sudatta's Designer Boutique for styling questions and order assistance. Find help with delivery, cancellations, refunds and your shopping experience.", "/contact");
import { PageShell, SectionHeader } from "@/components/ui/page-shell";
import { Button } from "@/components/ui/button";

const SUPPORT_CARDS = [
  {
    heading: "Fastest order support",
    body: "Open Profile > Orders for cancellation eligibility, refund status, courier updates, and support request options tied to your order.",
  },
  {
    heading: "Styling and bulk enquiries",
    body: (
      <>
        Email{" "}
        <a className="break-all font-semibold text-[var(--color-green)] hover:text-[var(--color-green-2)]" href="mailto:sudattasdesignerboutique@gmail.com">
          sudattasdesignerboutique@gmail.com
        </a>{" "}
        with your event date, order reference if available, and the assistance you need.
      </>
    ),
  },
];

export default function ContactSupportPage() {
  return (
    <PageShell>
      <SectionHeader headingAs="h1"
        label="Contact Support"
        title="Contact us for order and styling help."
        description="For delivery updates, cancellation questions, refund status, or styling assistance, start with the order detail page in your profile. That gives our team the exact order context immediately."
        className="max-w-4xl"
      />

      <div className="mt-8 grid gap-4 lg:grid-cols-2">
        {SUPPORT_CARDS.map((card) => (
          <div key={card.heading} className="rounded-[var(--radius-md)] border border-[var(--color-line)] bg-[var(--color-surface-soft)] p-5 lg:p-6">
            <h2 className="text-xs font-semibold uppercase tracking-[0.24em] text-[var(--color-accent-gold)]">
              {card.heading}
            </h2>
            <p className="mt-3 text-sm leading-7 text-[var(--color-muted)]">{card.body}</p>
          </div>
        ))}
      </div>

      <div className="mt-8 flex flex-col gap-3 border-t border-[var(--color-line)] pt-8 lg:flex-row">
        <Button asChild>
          <Link
            href="/profile"
            data-button-press
          >
            Go To Orders
          </Link>
        </Button>
        <Button asChild variant="outline">
          <Link
            href="/returns-exchanges"
            data-button-press
          >
            Returns &amp; Exchanges
          </Link>
        </Button>
      </div>
    </PageShell>
  );
}
