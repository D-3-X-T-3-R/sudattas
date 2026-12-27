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
      intro="We keep our cancellation window simple, and your order page always shows whether cancellation is still available."
      sections={[
        {
          heading: `Cancelling within ${cancelWindowHours} hours`,
          body: [
            `You can cancel your order yourself, free of charge, within ${cancelWindowHours} hours of placing it. Just use the cancel option on your order page.`,
            "Once you cancel, we stop the order before it ships and start your refund right away.",
          ],
        },
        {
          heading: `After the ${cancelWindowHours}-hour window`,
          body: [
            "Once the window closes and your order is on its way, you can no longer cancel it yourself.",
            "If you still don't want the order, you can refuse it at delivery, or contact support once it arrives. See our Returns & Exchanges page for what happens next.",
          ],
        },
        {
          heading: "Refunds for prepaid orders",
          body: [
            "If you paid online, your refund goes back to your original payment method once your cancellation is processed.",
            "You'll see your refund status right on your order page as soon as it's confirmed.",
          ],
        },
      ]}
    />
  );
}
