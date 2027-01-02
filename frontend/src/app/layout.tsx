import type { Metadata } from "next";
import { headers } from "next/headers";
import { Allura, Montserrat, Playfair_Display } from "next/font/google";
import "./globals.css";
import { Providers } from "@/components/providers";
import { StorefrontProvider } from "@/context/storefront-context";
import { AppErrorBoundary } from "@/components/app-error-boundary";
import { SiteHeader } from "@/components/site-header";
import { EdgeSwipeBack } from "@/components/edge-swipe-back";
import { MobileElasticOverscroll } from "@/components/mobile-elastic-overscroll";
import { ButtonPressFeedback } from "@/components/button-press-feedback";
import { CookieConsentBanner } from "@/components/cookie-consent-banner";
import { siteUrl } from "@/lib/site-url";
import { STOREFRONT_GATE_HEADER } from "@/lib/storefront-readiness";
import { safeJsonLd } from "@/lib/json-ld";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { pageMetadata } from "@/lib/page-metadata";
import { includesOrganizationSchema, NONCE_HEADER, PATH_HEADER } from "@/lib/document-security";

/** Headings: Playfair Display */
const playfair = Playfair_Display({
  variable: "--font-display",
  subsets: ["latin"],
  weight: ["400", "500", "600", "700"],
});

/** Body / UI: Montserrat */
const sans = Montserrat({
  variable: "--font-sans",
  subsets: ["latin"],
  weight: ["400", "500", "600", "700"],
});

const allura = Allura({
  variable: "--font-allura-heading",
  subsets: ["latin"],
  weight: "400",
  display: "swap",
});

export const metadata: Metadata = {
  metadataBase: new URL(siteUrl()),
  ...pageMetadata("Indian Sarees & Ethnic Wear | Sudatta's Designer Boutique", "Discover Indian sarees and ethnic wear at Sudatta's Designer Boutique. Explore our collections, product details and styling options online.", "/"),
};

export default async function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  const requestHeaders = await headers();
  const nonce = requestHeaders.get(NONCE_HEADER) ?? undefined;
  const showOrganization = includesOrganizationSchema(requestHeaders.get(PATH_HEADER) ?? "/");
  const storefrontGated = requestHeaders.get(STOREFRONT_GATE_HEADER) === "1";
  const base = siteUrl();
  const organizationJsonLd = {
    "@context": "https://schema.org",
    "@type": "Organization",
    "@id": `${base}/#organization`,
    name: "Sudatta's Designer Boutique",
    url: base,
    logo: `${base}${BRAND_LOGO_IMAGE.src}`,
    sameAs: [base],
  };

  return (
    <html lang="en">
      <head>
        {showOrganization && <script
          nonce={nonce}
          type="application/ld+json"
          dangerouslySetInnerHTML={{ __html: safeJsonLd(organizationJsonLd) }}
        />}
      </head>
      <body
        className={`${playfair.variable} ${sans.variable} ${allura.variable} font-sans antialiased bg-[var(--background)] text-[var(--foreground)] [--storefront-max-width:1920px] has-[[data-storefront-header]]:[--storefront-gutter:max(0px,calc((100%-var(--storefront-max-width))/2))]`}
      >
        <div className="storefront-root flex min-h-dvh w-full min-w-0 flex-col">
          <EdgeSwipeBack />
          <MobileElasticOverscroll />
          <ButtonPressFeedback />
          {storefrontGated ? (
            <div className="elastic-scroll-content flex w-full min-w-0 flex-1 flex-col" data-storefront-elastic-content>{children}</div>
          ) : (
            <Providers>
              <AppErrorBoundary>
                <StorefrontProvider>
                  <SiteHeader />
                  <div
                    className="elastic-scroll-content mx-auto flex w-full min-w-0 flex-1 flex-col [body:has([data-storefront-header])_&]:max-w-[var(--storefront-max-width)]"
                    data-storefront-elastic-content
                  >
                    {children}
                  </div>
                  <CookieConsentBanner />
                </StorefrontProvider>
              </AppErrorBoundary>
            </Providers>
          )}
        </div>
      </body>
    </html>
  );
}
