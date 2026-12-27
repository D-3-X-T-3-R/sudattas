import { getStorefrontSettings } from "@/lib/storefront-settings-server";
import { PolicyPageShell } from "@/components/policy-page-shell";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("Cancellation Policy | Sudatta's Designer Boutique", "Read Sudatta's cancellation policy before placing an order. Learn how order status affects cancellation eligibility and where to request help with your purchase.", "/cancellation-policy");

export default async function CancellationPolicyPage() {
  const { cancelWindowHours } = await getStorefrontSettings();
  return (
    <PolicyPageShell
      eyebrow="Cancellation Policy"
      title={`You can cancel your order within ${cancelWindowHours} hours of placing it.`}
      intro="Your purchase details show whether cancellation is still available and let you follow any refund through to completion."
      sections={[
        {
          heading: `Cancelling within ${cancelWindowHours} hours`,
          body: [
            `Use the cancellation option in your account within ${cancelWindowHours} hours of purchase. There is no cancellation fee.`,
            "We stop dispatch and begin your refund as soon as the cancellation is confirmed.",
          ],
        },
        {
          heading: `After the ${cancelWindowHours}-hour window`,
          body: [
            "After the window closes and dispatch begins, self-service cancellation is no longer available.",
            "If you still don't want the order, you can refuse it at delivery, or contact support once it arrives. See our Returns & Exchanges page for what happens next.",
          ],
        },
        {
          heading: "Refunds for prepaid orders",
          body: [
            "If you paid online, your refund goes back to your original payment method once your cancellation is processed.",
            "Follow progress in your account once the refund is confirmed.",
          ],
        },
      ]}
    />
  );
}
