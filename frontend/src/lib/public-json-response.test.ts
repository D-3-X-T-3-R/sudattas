// @vitest-environment node
import { describe, expect, it } from "vitest";
import { publicJsonResponse } from "./public-json-response";

describe("public catalog validators", () => {
  it("returns 304 only for matching content, and changes the tag when data changes", async () => {
    const initial = publicJsonResponse({ products: [1] }, new Request("https://example.com/api/products"));
    const etag = initial.headers.get("etag")!;
    const request = new Request("https://example.com/api/products", { headers: { "If-None-Match": etag } });
    const unchanged = publicJsonResponse({ products: [1] }, request);
    expect(unchanged.status).toBe(304);
    expect(await unchanged.text()).toBe("");
    const changed = publicJsonResponse({ products: [2] }, request);
    expect(changed.status).toBe(200);
    expect(changed.headers.get("etag")).not.toBe(etag);
    expect(changed.headers.get("cache-control")).not.toContain("no-transform");
  });
});
