import { useState, type FormEvent } from "react";
import Link from "next/link";
import { Accordion } from "@/components/ui/accordion";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NativeSelect } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";
import { ProfileSection } from "@/domains/profile/components/profile-section";
import { textActionClass } from "@/domains/profile/components/text-action";

const SUPPORT_EMAIL = "sudattasdesignerboutique@gmail.com";
const TOPICS = ["Order", "Payment", "Refund", "Shipping", "Account"];
const labelClass = "mb-1 block text-xs text-[var(--color-muted)]";
const headingClass = "text-base font-semibold text-[var(--color-ink)]";
const inlineLinkClass = "text-[var(--color-green)] underline underline-offset-2";

/** How to reach us, a message form, then common questions. */
export function ProfileSupport({ displayName, displayEmail, orderIds }: {
  displayName: string;
  displayEmail: string;
  orderIds: string[];
}) {
  const [topic, setTopic] = useState(TOPICS[0]);
  const [orderId, setOrderId] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  const writeEmail = (event: FormEvent) => {
    event.preventDefault();
    if (!message.trim()) {
      setError("Please describe your issue.");
      return;
    }
    const subject = `${orderId ? `Order #${orderId} - ` : ""}${topic} support request`;
    const body = [
      `Customer: ${displayName}`,
      `Email: ${displayEmail}`,
      orderId ? `Order ID: ${orderId}` : "",
      "",
      message.trim(),
    ].filter((line, index) => line || index === 3).join("\n");
    window.location.href = `mailto:${SUPPORT_EMAIL}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
  };

  return (
    <ProfileSection title="Support">
      <Card className="divide-y divide-[var(--color-line)] p-0 *:p-4 lg:*:p-6">
        <section aria-labelledby="support-contact">
          <h3 id="support-contact" className={headingClass}>Contact us</h3>
          <div className="mt-1 flex flex-wrap gap-x-6">
            <a href="tel:+919073764577" className={textActionClass}>Phone / WhatsApp: +91 90737 64577</a>
            <a href={`mailto:${SUPPORT_EMAIL}`} className={`${textActionClass} break-all`}>{SUPPORT_EMAIL}</a>
          </div>
          <p className="text-sm text-[var(--color-muted)]">Mon-Sat, 10 AM to 7 PM IST. We usually reply within 24 hours.</p>
        </section>

        <form noValidate onSubmit={writeEmail} aria-labelledby="support-message-heading">
          <h3 id="support-message-heading" className={headingClass}>Send a message</h3>
          <div className="mt-3 grid gap-4 lg:grid-cols-2">
            <div>
              <label htmlFor="support-topic" className={labelClass}>Topic</label>
              <NativeSelect id="support-topic" value={topic} onChange={(event) => setTopic(event.target.value)}>
                {TOPICS.map((option) => <option key={option}>{option}</option>)}
              </NativeSelect>
            </div>
            <div>
              <label htmlFor="support-order" className={labelClass}>Order (optional)</label>
              <NativeSelect id="support-order" value={orderId} onChange={(event) => setOrderId(event.target.value)}>
                <option value="">No order</option>
                {orderIds.map((id) => <option key={id} value={id}>Order #{id}</option>)}
              </NativeSelect>
            </div>
            <div className="lg:col-span-2">
              <label htmlFor="support-message" className={labelClass}>Message</label>
              <Textarea
                id="support-message"
                required
                maxLength={2000}
                rows={4}
                value={message}
                onChange={(event) => { setMessage(event.target.value); setError(""); }}
                aria-invalid={!!error}
                aria-describedby="support-message-note"
              />
              {error ? <p data-error="true" role="alert" className="mt-1 text-sm text-[var(--color-error)]">{error}</p> : null}
              <p id="support-message-note" className="mt-1 text-xs text-[var(--color-muted)]">This opens your email app, where you can attach photos before sending.</p>
            </div>
          </div>
          <Button type="submit" className="mt-4 w-full lg:w-auto">Write email</Button>
        </form>

        <section aria-labelledby="support-faq">
          <h3 id="support-faq" className={headingClass}>Common questions</h3>
          <div className="[&>details:last-child]:border-b-0">
            <Accordion title="Where is my order?">Open Orders and tap &ldquo;Track order&rdquo; to see the latest courier update.</Accordion>
            <Accordion title="Can I cancel an order?">Yes, for a short time after ordering. If you can still cancel, the option is shown on the order. After that, you can refuse the parcel at delivery or contact us.</Accordion>
            <Accordion title="When will my refund arrive?">Usually 3-7 business days after it is processed.</Accordion>
            <Accordion title="How do exchanges work?">See our <Link href="/returns-exchanges" className={inlineLinkClass}>returns and exchanges policy</Link>.</Accordion>
          </div>
        </section>
      </Card>
    </ProfileSection>
  );
}
