// @vitest-environment node
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("server-only", () => ({}));
vi.mock("@/lib/forwarded-ip", () => ({ forwardedIpHeadersFromCurrentRequest: vi.fn().mockResolvedValue({}) }));
vi.mock("@/lib/server-guest-session", () => ({
  mintGuestSessionIdSingleFlight: vi.fn().mockResolvedValue("guest"),
  withRecoveredGuestSession: vi.fn(async (_id, _headers, operation) => ({ value: await operation("guest") })),
}));
vi.mock("@/lib/storefront-queries", () => ({ fetchCategoriesWithSession: vi.fn().mockResolvedValue([]) }));
vi.mock("@/lib/graphql-client", () => ({ gqlWithSession: vi.fn() }));
import { gqlWithSession } from "@/lib/graphql-client";
import { getPublicCatalog } from "./public-catalog-server";
const query = vi.mocked(gqlWithSession);
beforeEach(() => query.mockReset());

describe("public catalog directory", () => {
  it("fetches beyond the backend's first 50 rows", async () => {
    const firstPage = Array.from({ length: 50 }, (_, index) => ({ productId: String(index + 1), name: `Piece ${index + 1}`, slug: `piece-${index + 1}` }));
    query.mockResolvedValueOnce({ searchProduct: firstPage }).mockResolvedValueOnce({ searchProduct: [{ productId: "51", name: "Last piece", slug: "last-piece" }] });
    expect((await getPublicCatalog()).products).toHaveLength(51);
    expect(query.mock.calls[1][2]).toEqual({ search: { limit: "50", offset: "50" } });
  });
  it("excludes test products and propagates backend failures instead of publishing an incomplete sitemap", async () => {
    query.mockResolvedValueOnce({ searchProduct: [{ productId: "1", name: "test_hidden" }, { productId: "2", name: "Saree", slug: "saree" }] });
    expect((await getPublicCatalog()).products.map(product => product.productId)).toEqual(["2"]);
    query.mockRejectedValueOnce(new Error("Catalog unavailable"));
    await expect(getPublicCatalog()).rejects.toThrow("Catalog unavailable");
  });
});
