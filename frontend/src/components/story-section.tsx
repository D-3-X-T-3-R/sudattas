"use client";

import { useState, type FormEvent } from "react";
import { Section } from "@/components/ui/section";
import { HeroHeading, Kicker } from "@/components/ui/typography";
import { ScrollReveal } from "@/components/scroll-reveal";
import { subscribeToNewsletter, NewsletterSignupError } from "@/lib/newsletter-api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export function StorySection() {
  const [email, setEmail] = useState("");
  const [website, setWebsite] = useState("");
  const [status, setStatus] = useState<"idle" | "submitting" | "done">("idle");
  const [error, setError] = useState("");

  const handleSubmit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (status === "submitting") return;
    setError("");
    setStatus("submitting");
    try {
      await subscribeToNewsletter(email, website);
      setStatus("done");
      setEmail("");
    } catch (err) {
      setStatus("idle");
      setError(
        err instanceof NewsletterSignupError ? err.message : "Could not subscribe. Please try again."
      );
    }
  };

  return (
    <Section id="story" fullWidth className="bg-deep-feature py-16 lg:py-24">
      <ScrollReveal>
        <div className="mx-auto max-w-2xl px-[var(--gutter-mobile)] text-center lg:px-[var(--gutter-tablet)]">
          <Kicker tone="inverse">Stay in the loop</Kicker>
          <HeroHeading as="h2" inverse size="sm" typeface="allura" className="mt-4 whitespace-nowrap" style={{ fontSize: "clamp(1rem, 5vw, 3rem)" }}>
            Get the next drop first.
          </HeroHeading>
          <p className="mt-6 text-sm leading-relaxed text-[var(--color-on-deep-muted)] lg:text-base">
            Weekly releases. No spam. Unsubscribe anytime.
          </p>
          {status === "done" ? (
            <p className="mx-auto mt-8 max-w-md text-sm font-medium text-[var(--color-gold-on-green)]">
              You&rsquo;re in. Thanks for subscribing.
            </p>
          ) : (
            <form
              onSubmit={handleSubmit}
              className="mx-auto mt-8 flex max-w-md flex-col gap-3 [--color-error:var(--color-error-on-deep)] lg:flex-row"
            >
              <div className="absolute -left-[10000px]" aria-hidden="true">
                <label htmlFor="newsletter-website">Website</label>
                <input id="newsletter-website" name="website" tabIndex={-1} autoComplete="off" value={website} onChange={event => setWebsite(event.target.value)} />
              </div>
              <label htmlFor="newsletter-email" className="sr-only">
                Email address
              </label>
              <div className="lg:flex-1">
                <Input
                  id="newsletter-email"
                  type="email"
                  name="email"
                  maxLength={254}
                  autoComplete="email"
                  required
                  placeholder="you@example.com"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  disabled={status === "submitting"}
                  className="h-[var(--control-height-lg)] border-white/20 bg-white/10 px-5 text-[var(--color-on-deep)] placeholder:text-[var(--color-on-deep-muted)] focus:border-[var(--color-gold)] focus:bg-white/10 focus:ring-1 focus:ring-[var(--color-gold)]"
                />
              </div>
              <Button
                type="submit"
                disabled={status === "submitting"}
                variant="gold" size="lg"
              >
                {status === "submitting" ? "Submitting…" : "Notify me"}
              </Button>
            </form>
          )}
          {error ? (
            <p data-error="true" className="mt-3 text-sm text-[var(--color-error)] [--color-error:var(--color-error-on-deep)]" role="alert">
              {error}
            </p>
          ) : null}
        </div>
      </ScrollReveal>
    </Section>
  );
}
