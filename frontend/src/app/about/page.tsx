import { PolicyPageShell } from "@/components/policy-page-shell";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("About Sudatta's | Indian Sarees & Ethnic Wear", "Meet Sudatta's Designer Boutique and learn how we curate Indian sarees and ethnic wear, with clear product details and helpful order support.", "/about");

export default function AboutPage() {
  return (
    <PolicyPageShell
      eyebrow="About Sudatta's"
      title="A boutique focused on Indian sarees and ethnic wear."
      intro="Sudatta's curates Indian sarees and ethnic wear with a balance of traditional drape and modern styling. Our storefront is designed to keep product, payment, and delivery status transparent at every stage."
      sections={[
        {
          heading: "What we focus on",
          body: [
            "We focus on quality-led selection, clear product presentation, and reliable order updates from checkout to delivery.",
            "Each order timeline is tied to verified payment, shipment milestones, and support-ready status updates so customers can make decisions confidently.",
          ],
        },
        {
          heading: "How we support customers",
          body: [
            "For order, cancellation, refund, and delivery queries, support is anchored to your order details to reduce back-and-forth and avoid ambiguity.",
            "For sizing or styling help before placing an order, our support team can guide fit expectations using available product details.",
          ],
        },
      ]}
    />
  );
}
