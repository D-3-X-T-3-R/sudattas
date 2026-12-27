import { PolicyPageShell } from "@/components/policy-page-shell";
import { pageMetadata } from "@/lib/page-metadata";

export const metadata = pageMetadata("Size & Fit Guide | Sudatta's Designer Boutique", "Find sizing and fit guidance for sarees, kurtis and occasion wear at Sudatta's Designer Boutique, with tips for checking measurements and choosing your fit.", "/size-fit-guide");

export default function SizeFitGuidePage() {
  return (
    <PolicyPageShell
      eyebrow="Size & Fit Guide"
      title="Choosing the right size for sarees and kurtis."
      intro="Fabric, drape style, and cut can change how a product feels on the body. Use this guide as directional help and contact us if you are unsure between options."
      sections={[
        {
          heading: "Sarees: blouse measurements and drape",
          body: [
            "Most sarees are drape-driven, and the final look depends on blouse fit, pleat style, and pallu drape.",
            "Check product fabric details and fall behavior. If you need help deciding for an event, contact support before ordering.",
          ],
        },
        {
          heading: "Kurtis: measurements and cut",
          body: [
            "The same labelled size can feel different depending on the cut and fabric structure.",
            "Review available size options and choose based on your comfortable bust/waist/hip preferences rather than label familiarity alone.",
          ],
        },
        {
          heading: "When size options are limited",
          body: [
            "Some products may have limited or free-size style availability depending on stock and design.",
            "Ask us about the style and measurements before buying if you are unsure which option to choose.",
          ],
        },
      ]}
    />
  );
}
