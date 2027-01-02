import Link from "next/link";
import { Accordion } from "@/components/ui/accordion";

export const SUPPORT_EMAIL = "sudattasdesignerboutique@gmail.com";
export const SUPPORT_HOURS = "Mon-Sat, 10 AM to 7 PM IST. We usually reply within 24 hours.";

/** Common questions, shared by the contact page and the profile's Support tab. */
export function SupportFaq() {
  return (
    <div className="[&>details:last-child]:border-b-0">
      <Accordion title="Where is my order?">Open Orders in your profile and tap &ldquo;Track order&rdquo; to see the latest courier update.</Accordion>
      <Accordion title="Can I cancel an order?">Yes, for a short time after ordering. If you can still cancel, the option is shown on the order. After that, you can refuse the parcel at delivery or contact us.</Accordion>
      <Accordion title="When will my refund arrive?">Usually 3-7 business days after it is processed.</Accordion>
      <Accordion title="How do exchanges work?">See our <Link href="/returns-exchanges" className="text-[var(--color-green)] underline underline-offset-2">returns and exchanges policy</Link>.</Accordion>
    </div>
  );
}
