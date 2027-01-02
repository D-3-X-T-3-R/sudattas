import { PolicyPageShell } from "@/components/policy-page-shell";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("COD & Prepaid Payment Guide | Sudatta's Boutique", "Compare prepaid and cash on delivery options at Sudatta's Designer Boutique. Learn how payments work and choose the payment method that suits your order.", "/payment-guide");

export default function PaymentGuidePage() {
  return (
    <PolicyPageShell
      eyebrow="COD & Prepaid Guide"
      title="Choose how you would like to pay."
      intro="You can pay online (Prepaid), or in cash when your order arrives (Cash on Delivery). Both options are available on every order, at no extra charge."
      sections={[
        {
          heading: "Paying online (Prepaid)",
          body: [
            "Online payment is verified before dispatch. Confirmation usually takes just a few seconds.",
            "If your payment shows as pending, please wait for a status update rather than placing a second order. Contact support if it doesn't clear.",
          ],
        },
        {
          heading: "Cash on Delivery (COD)",
          body: [
            "Just select Cash on Delivery at checkout, and pay in cash when your order is delivered. There's no extra fee for choosing COD.",
          ],
        },
        {
          heading: "If your payment doesn't go through",
          body: [
            "You can try again right away from your bag. You're only charged once a payment actually succeeds.",
            "If your bank shows a debit without a purchase confirmation, send support the purchase and payment references so we can investigate.",
          ],
        },
      ]}
    />
  );
}
