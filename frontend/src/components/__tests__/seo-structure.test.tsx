import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { HeroHeading } from "@/components/ui/typography";
import { PageShell, SectionHeader } from "@/components/ui/page-shell";
import { StorePageSkeleton, ProductPageSkeleton } from "@/components/page-skeletons";
import { pageMetadata, conciseDescription } from "@/lib/page-metadata";
import { commercePolicies } from "@/lib/commerce-policies";
import { metadata as bagMetadata } from "@/app/bag/layout";
import { metadata as profileMetadata } from "@/app/profile/layout";
import { metadata as wishlistMetadata } from "@/app/wishlist/layout";

vi.mock("@/lib/site-url", () => ({ siteUrl: () => "https://example.com" }));

describe("storefront SEO structure", () => {
  it("keeps account pages private with their own canonical URLs", () => {
    for (const [path, metadata] of [["bag", bagMetadata], ["profile", profileMetadata], ["wishlist", wishlistMetadata]] as const) {
      expect(metadata.robots).toMatchObject({ index: false, follow: true });
      expect(metadata.alternates?.canonical).toBe(`https://example.com/${path}`);
    }
  });
  it("does not duplicate main landmarks when a loading fallback is streamed with a page", () => {
    const html = renderToStaticMarkup(<><StorePageSkeleton /><ProductPageSkeleton /><PageShell>Page content</PageShell></>);
    expect(html.match(/<main\b/g)).toHaveLength(1);
  });

  it("keeps descriptions within 160 characters without splitting a word", () => {
    const description = conciseDescription("Explore our boutique collection. ".repeat(8));
    expect(description.length).toBeLessThanOrEqual(160);
    expect(description).toMatch(/…$/);
    expect(conciseDescription("A clear short description.")).toBe("A clear short description.");
  });

  it("describes shipping and returns without inventing prices or general return eligibility", () => {
    const policy = commercePolicies("https://example.com");
    expect(policy.shippingDetails.shippingDestination.addressCountry).toBe("IN");
    expect(policy.shippingDetails).not.toHaveProperty("shippingRate");
    expect(policy.hasMerchantReturnPolicy.returnPolicyCategory).toContain("MerchantReturnNotPermitted");
    expect(policy.hasMerchantReturnPolicy.merchantReturnLink).toBe("https://example.com/returns-exchanges");
  });
  it("exposes a page title as H1 while keeping secondary headings as H2", () => {
    const html = renderToStaticMarkup(<>
      <SectionHeader headingAs="h1" title="Sarees" />
      <HeroHeading as="h2">Our story</HeroHeading>
    </>);
    expect(html.match(/<h1\b/g)).toHaveLength(1);
    expect(html).toContain("<h2");
    expect(html).toContain("Sarees</h1>");
  });

  it("keeps canonical and social URLs specific to each page", () => {
    const metadata = pageMetadata("Sarees", "Explore our sarees", "/collections/sarees");
    expect(metadata.alternates?.canonical).toBe("https://example.com/collections/sarees");
    expect(metadata.openGraph).toMatchObject({
      title: "Sarees", url: "https://example.com/collections/sarees",
      images: [{ url: "https://example.com/brand-logo.webp", alt: "Sarees" }],
    });
    expect(metadata.twitter).toMatchObject({ card: "summary_large_image", title: "Sarees" });
  });

  it("uses the product image for social previews when supplied", () => {
    expect(pageMetadata("Kurti", "Product details", "/product/kurti", "https://images.example.com/kurti.webp").openGraph)
      .toMatchObject({ images: [{ url: "https://images.example.com/kurti.webp", alt: "Kurti" }] });
  });
});
