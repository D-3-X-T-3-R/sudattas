import Image from "next/image";
import Link from "next/link";
import { Button } from "@/components/ui/button";
import { PageShell } from "@/components/ui/page-shell";
import { Kicker, SectionHeading } from "@/components/ui/typography";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("About Sudatta's | Indian Sarees & Ethnic Wear", "Meet Sudatta's Designer Boutique and learn how we curate Indian sarees and ethnic wear, with clear product details and helpful order support.", "/about");

const POINTS = [
  {
    heading: "The craft",
    body: "From loom to wardrobe, every piece is finished by hand, in small batches, with time-honoured techniques.",
  },
  {
    heading: "The selection",
    body: "We choose each piece for its quality, and show its details, sizes and price clearly before you buy.",
  },
  {
    heading: "The help",
    body: "Not sure about size or styling? Ask us before you order. Afterwards, you can follow your order from your profile.",
  },
];

export default function AboutPage() {
  return (
    <PageShell>
      <section className="grid gap-6 lg:grid-cols-2 lg:items-center lg:gap-14">
        <div className="max-w-xl lg:order-2">
          <Kicker tone="accent">About Sudatta&apos;s</Kicker>
          <SectionHeading as="h1" className="mt-2">A boutique focused on Indian sarees and ethnic wear.</SectionHeading>
          <p className="mt-4 text-base leading-relaxed text-[var(--color-muted)]">
            Sudatta&apos;s curates Indian sarees and ethnic wear with a balance of traditional drape and modern styling.
          </p>
          <div className="mt-6 flex flex-col gap-2 lg:flex-row">
            <Button asChild size="lg"><Link href="/collections" data-button-press>Shop the collection</Link></Button>
            <Button asChild size="lg" variant="outline"><Link href="/contact" data-button-press>Contact us</Link></Button>
          </div>
        </div>
        <div className="relative aspect-[4/5] overflow-hidden rounded-[var(--radius-panel)] bg-[var(--color-surface-soft)] shadow-[var(--shadow-soft)] lg:aspect-square">
          <Image
            src="/hero/hero-sudattas-6.webp"
            alt="Four women wearing Sudatta's sarees"
            fill
            priority
            sizes="(width < 64rem) 100vw, 50vw"
            className="object-cover object-top"
          />
        </div>
      </section>
      <div className="mt-10 grid gap-8 border-t border-[var(--color-line)] pt-8 lg:mt-16 lg:grid-cols-3 lg:gap-14 lg:pt-12">
        {POINTS.map(({ heading, body }) => (
          <section key={heading}>
            <h2 className="font-display text-xl text-[var(--color-ink)] lg:text-2xl">{heading}</h2>
            <p className="mt-2 text-sm leading-relaxed text-[var(--color-muted)]">{body}</p>
          </section>
        ))}
      </div>
    </PageShell>
  );
}
