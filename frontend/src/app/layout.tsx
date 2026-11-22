import type { Metadata } from "next";
import { headers } from "next/headers";
import { Montserrat, Playfair_Display } from "next/font/google";
import localFont from "next/font/local";
import "./globals.css";
import { Providers } from "@/components/providers";
import { StorefrontProvider } from "@/context/storefront-context";
import { AppErrorBoundary } from "@/components/app-error-boundary";
import { SiteHeader } from "@/components/site-header";
import { CookieConsentBanner } from "@/components/cookie-consent-banner";
import { siteUrl } from "@/lib/site-url";
import { STOREFRONT_GATE_HEADER } from "@/lib/storefront-readiness";
import { safeJsonLd } from "@/lib/json-ld";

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

const brandHeading = localFont({
  src: "./fonts/SudattasDesignerBoutique-Regular.ttf",
  variable: "--font-brand-heading",
  weight: "400",
  style: "normal",
  display: "swap",
});

export const metadata: Metadata = {
  title: "Sudatta's | Designer Sarees",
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
    name: "Sudatta's",
    url: base,
    logo: `${base}/logo.png`,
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
        className={`${playfair.variable} ${sans.variable} ${brandHeading.variable} font-sans antialiased bg-[var(--background)] text-[var(--foreground)]`}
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
