export const NONCE_HEADER = "x-document-nonce";
export const PATH_HEADER = "x-document-path";

export function documentCsp(nonce: string): string {
  let graphqlOrigin = "";
  try { graphqlOrigin = new URL(process.env.NEXT_PUBLIC_GRAPHQL_URL ?? "").origin; } catch { /* same-origin */ }
  const imageHost = process.env.NEXT_PUBLIC_IMAGE_HOST;
  return [
    "default-src 'self'",
    `script-src 'self' 'nonce-${nonce}'${process.env.NODE_ENV === "development" ? " 'unsafe-eval'" : ""} https://accounts.google.com https://checkout.razorpay.com https://*.razorpay.com`,
    "script-src-attr 'none'",
    // React, Radix and motion use style attributes. Script execution remains nonce-restricted.
    "style-src 'self' 'unsafe-inline'",
    `img-src 'self' data: blob: https://images.unsplash.com https://*.googleusercontent.com https://*.r2.dev https://*.razorpay.com${imageHost ? ` https://${imageHost}` : ""}`,
    "font-src 'self' data:",
    `connect-src 'self' https://accounts.google.com https://checkout.razorpay.com https://*.razorpay.com https://*.r2.cloudflarestorage.com${graphqlOrigin ? ` ${graphqlOrigin}` : ""}`,
    "frame-src https://accounts.google.com https://checkout.razorpay.com https://*.razorpay.com",
    "frame-ancestors 'self'", "object-src 'none'", "base-uri 'self'",
  ].join("; ");
}

export function includesOrganizationSchema(path: string): boolean {
  return !["/bag", "/profile", "/wishlist", "/checkout", "/imtheboss", "/account-deactivated", "/storefront-coming-soon"]
    .some(prefix => path === prefix || path.startsWith(`${prefix}/`));
}
