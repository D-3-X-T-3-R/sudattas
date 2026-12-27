import { renderToStaticMarkup } from "react-dom/server";
import ProductPage from "./page";
import { fetchCategoriesWithSession } from "@/lib/storefront-queries";
import { ProductPageClient } from "@/components/product-page-client";

vi.mock("next/headers", () => ({ headers: async () => new Headers() }));
vi.mock("next/navigation", () => ({ notFound: () => { throw new Error("Not found"); }, permanentRedirect: vi.fn() }));
vi.mock("@/lib/site-url", () => ({ siteUrl: () => "https://example.com" }));
vi.mock("@/lib/forwarded-ip", () => ({ forwardedIpHeadersFromCurrentRequest: async () => ({}) }));
vi.mock("@/lib/server-guest-session", () => ({
  mintGuestSessionIdSingleFlight: async () => "guest-session",
  withRecoveredGuestSession: async (_session: string, _headers: unknown, load: (session: string) => Promise<unknown>) => ({ value: await load("guest-session") }),
}));
vi.mock("@/lib/storefront-queries", () => ({
  fetchCategoriesWithSession: vi.fn(),
  fetchSizesWithSession: async () => [],
  fetchProductsListWithSession: async () => [],
  fetchProductByUrlKeyWithVariantStock: async () => ({ productId: "12", slug: "test-kurti", name: "Test Kurti", amountPaise: "100000", categoryId: "7" }),
}));
vi.mock("@/components/product-page-client", () => ({ ProductPageClient: vi.fn(() => null) }));

it.each([true, false])("takes exchange eligibility (%s) from the product's own category", async (exchangeEligible) => {
  vi.mocked(ProductPageClient).mockClear();
  vi.mocked(fetchCategoriesWithSession).mockResolvedValue([
    { categoryId: "1", name: "Other category", exchangeEligible: !exchangeEligible },
    { categoryId: "7", name: "Kurtis", exchangeEligible },
  ]);
  renderToStaticMarkup(await ProductPage({ params: Promise.resolve({ id: "test-kurti" }) }));
  expect(vi.mocked(ProductPageClient).mock.calls[0][0].product).toMatchObject({ collection: "Kurtis", exchangeEligible });
});
