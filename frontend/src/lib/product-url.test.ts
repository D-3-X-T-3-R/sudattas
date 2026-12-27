import { describe, expect, it, vi, beforeEach } from "vitest";
import { productPath } from "./product-url";
import { fetchProductByIdWithVariantStock, fetchProductByUrlKeyWithVariantStock } from "./storefront-queries";
import { gqlWithSession } from "./graphql-client";

vi.mock("./graphql-client", () => ({ gqlWithSession: vi.fn() }));
const query = vi.mocked(gqlWithSession);
beforeEach(() => query.mockReset());

describe("product URL resolution", () => {
  it("uses slugs without changing commerce IDs", () => {
    expect(productPath({ id: "368", slug: "folk-fusion" })).toBe("/product/folk-fusion");
  });
  it("resolves a slug to its exact product", async () => {
    query.mockResolvedValue({ searchProduct: [{ productId: "368", slug: "folk-fusion" }] });
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "folk-fusion")).toMatchObject({ productId: "368" });
    expect(query).toHaveBeenCalledWith("guest", expect.any(String), { search: { urlKey: "folk-fusion", limit: "2" } }, {});
  });
  it("resolves a slug case-insensitively", async () => {
    query.mockResolvedValue({ searchProduct: [{ productId: "368", slug: "folk-fusion" }] });
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "Folk-Fusion")).toMatchObject({ productId: "368" });
  });
  it("rejects unknown slugs rather than accepting the first product", async () => {
    query.mockResolvedValue({ searchProduct: [{ productId: "6", slug: "kurti-5" }] });
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "does-not-exist")).toBeNull();
    expect(query).toHaveBeenCalledTimes(1);
  });
  it("rejects duplicate slugs instead of choosing a product", async () => {
    query.mockResolvedValue({ searchProduct: [{ productId: "1", slug: "DUP" }, { productId: "2", slug: "DUP" }] });
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "DUP")).toBeNull();
  });
  it("does not send malformed keys or invalid IDs to the backend", async () => {
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "bad/value")).toBeNull();
    expect(await fetchProductByIdWithVariantStock("guest", "folk-fusion")).toBeNull();
    expect(query).not.toHaveBeenCalled();
  });
  it("preserves a legacy numeric ID only when it matches the response", async () => {
    query.mockResolvedValueOnce({ searchProduct: [] }).mockResolvedValueOnce({ searchProduct: [{ productId: "368", slug: "folk-fusion" }] });
    expect(await fetchProductByUrlKeyWithVariantStock("guest", "368")).toMatchObject({ productId: "368" });
  });
  it("rejects a mismatched numeric-ID result", async () => {
    query.mockResolvedValue({ searchProduct: [{ productId: "6" }] });
    expect(await fetchProductByIdWithVariantStock("guest", "999999")).toBeNull();
  });
});
