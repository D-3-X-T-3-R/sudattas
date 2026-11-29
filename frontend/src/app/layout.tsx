import type { Metadata } from "next";
import { headers } from "next/headers";
import { Allura, Montserrat, Playfair_Display } from "next/font/google";
import "./globals.css";
import { Providers } from "@/components/providers";
import { StorefrontProvider } from "@/context/storefront-context";
import { AppErrorBoundary } from "@/components/app-error-boundary";
import { SiteHeader } from "@/components/site-header";
import { CookieConsentBanner } from "@/components/cookie-consent-banner";
import { siteUrl } from "@/lib/site-url";
import { STOREFRONT_GATE_HEADER } from "@/lib/storefront-readiness";
import { safeJsonLd } from "@/lib/json-ld";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";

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
  title: "Sudatta's Designer Boutique",
  description: "Minimal luxury storefront for Sudatta's sarees.",
};

export default async function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  const requestHeaders = await headers();
  const storefrontGated = requestHeaders.get(STOREFRONT_GATE_HEADER) === "1";
  const base = siteUrl();
  const organizationJsonLd = {
    "@context": "https://schema.org",
    "@type": "Organization",
    name: "Sudatta's Designer Boutique",
    url: base,
    logo: `${base}${BRAND_LOGO_IMAGE.src}`,
    sameAs: [base],
  };

  return (
    <html lang="en">
      <head>
        <script
          type="application/ld+json"
          dangerouslySetInnerHTML={{ __html: safeJsonLd(organizationJsonLd) }}
        />
      </head>
      <body
        className={`${playfair.variable} ${sans.variable} ${allura.variable} font-sans antialiased bg-[var(--background)] text-[var(--foreground)]`}
      >
        <div className="storefront-root min-h-screen w-full min-w-0">
          {storefrontGated ? (
            children
          ) : (
            <Providers>
              <AppErrorBoundary>
                <StorefrontProvider>
                  <SiteHeader />
                  {children}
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
