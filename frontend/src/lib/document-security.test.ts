// @vitest-environment node
import { describe, expect, it, vi } from "vitest";
import { NextRequest } from "next/server";
import { documentCsp, includesOrganizationSchema } from "./document-security";
import { middleware } from "@/middleware";

vi.mock("server-only", () => ({}));

describe("document security", () => {
  it("requires nonces for inline scripts while retaining payment/sign-in hosts", () => {
    const scriptPolicy = documentCsp("test-nonce").split(";").find(value => value.trim().startsWith("script-src "))!;
    expect(scriptPolicy).toContain("'nonce-test-nonce'");
    expect(scriptPolicy).not.toContain("'unsafe-inline'");
    expect(scriptPolicy).toContain("https://accounts.google.com");
    expect(scriptPolicy).toContain("https://checkout.razorpay.com");
  });
  it("uses fresh trusted nonce/path headers even if the visitor supplies their own", async () => {
    const request = () => new NextRequest("https://example.com/imtheboss/login", { headers: { "x-document-nonce": "spoof", "x-document-path": "/" } });
    const first = await middleware(request());
    const second = await middleware(request());
    const nonce = first.headers.get("x-middleware-request-x-document-nonce");
    expect(nonce).toBeTruthy();
    expect(nonce).not.toBe("spoof");
    expect(nonce).not.toBe(second.headers.get("x-middleware-request-x-document-nonce"));
    expect(first.headers.get("Content-Security-Policy")).toContain(`'nonce-${nonce}'`);
    expect(first.headers.get("x-middleware-request-x-document-path")).toBe("/imtheboss/login");
    expect(first.headers.get("Cache-Control")).toContain("no-store");
    expect(first.headers.get("Cache-Control")).not.toContain("no-transform");
  });
  it("omits Organization markup on private paths without hiding public product schema", () => {
    for (const path of ["/bag", "/profile", "/profile/orders", "/wishlist", "/checkout/address", "/imtheboss/products"]) expect(includesOrganizationSchema(path)).toBe(false);
    expect(includesOrganizationSchema("/product/folk-fusion")).toBe(true);
  });
});
