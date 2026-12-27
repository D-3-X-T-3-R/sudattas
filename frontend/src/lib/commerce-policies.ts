/** Reflect the published policies; never invent a flat shipping price or return window. */
export function commercePolicies(base: string) {
  return {
    shippingDetails: {
      "@type": "OfferShippingDetails",
      shippingDestination: { "@type": "DefinedRegion", addressCountry: "IN" },
      shippingSettingsLink: `${base}/shipping-policy`,
      description: "Shipping within India. Available couriers and delivery charges are quoted for your address at checkout.",
    },
    hasMerchantReturnPolicy: {
      "@type": "MerchantReturnPolicy",
      applicableCountry: "IN",
      returnPolicyCategory: "https://schema.org/MerchantReturnNotPermitted",
      merchantReturnLink: `${base}/returns-exchanges`,
      description: "General returns are not offered. Eligible size exchanges and damaged or incorrect items are handled under the published policy.",
    },
  };
}
