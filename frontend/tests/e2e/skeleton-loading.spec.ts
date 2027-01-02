import { expect, test, type Page } from "@playwright/test";
import { encode } from "next-auth/jwt";
import { installCommerceMocks } from "./helpers/journey-commerce-mocks";

async function checkSkeleton(page: Page, name: string) {
  const region = page.getByRole("status", { name, exact: true });
  await expect(region).toBeVisible();
  await expect(region.locator("button, a, input")).toHaveCount(0);
  expect(await region.evaluate(node => node.scrollWidth <= node.clientWidth + 1)).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1)).toBe(true);
  const shape = region.locator("span[aria-hidden=true]").first();
  await expect(shape).toHaveCSS("animation-name", "none");
  const color = await shape.evaluate(node => getComputedStyle(node).backgroundColor);
  expect(color).not.toBe("rgba(0, 0, 0, 0)");
}

for (const width of [390, 1280]) {
  test(`storefront skeletons resolve to content at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await installCommerceMocks(page);
    let release!: () => void;
    const pending = new Promise<void>(resolve => { release = resolve; });
    await page.route("**/api/products**", async route => {
      await pending;
      await route.fulfill({ json: { products: [], error: null } });
    });
    await page.route("**/api/storefront-filters", async route => {
      await pending;
      await route.fulfill({ json: { categories: [], occasions: [], moods: [], error: null } });
    });
    await page.goto("/", { waitUntil: "domcontentloaded" });
    try {
      for (const name of ["Loading categories", "Loading moods and collections", "Loading featured products", "Loading products"]) {
        await checkSkeleton(page, name);
      }
    } finally { release(); }
    await expect(page.getByRole("status", { name: /^Loading (categories|moods and collections|featured products|products)$/ })).toHaveCount(0);
    await expect(page.getByRole("heading", { name: "Explore", exact: true })).toBeVisible();
  });

  test(`admin skeleton clears on failed request at ${width}px`, async ({ page, context, baseURL }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.emulateMedia({ reducedMotion: "reduce" });
    // A local signed test session exercises the existing middleware without changing auth rules.
    const token = await encode({ secret: process.env.AUTH_SECRET ?? "ci-test-nextauth-secret-at-least-32-chars", token: { isAdmin: true, sub: "skeleton-test" } });
    await context.addCookies([{ name: "next-auth.session-token", value: token, url: baseURL! }]);
    await page.route("**/api/auth/session", route => route.fulfill({ json: { user: { name: "Test admin" }, isAdmin: true, expires: "2099-01-01T00:00:00Z" } }));
    let release!: () => void;
    const pending = new Promise<void>(resolve => { release = resolve; });
    await page.route("**/api/admin/**", async route => {
      await pending;
      await route.fulfill({ status: 400, json: { ok: false, data: null, message: "Test request failed", errorCode: "TEST_FAILURE", fieldErrors: null, retryable: false } });
    });
    await page.goto("/imtheboss/orders", { waitUntil: "domcontentloaded" });
    try { await checkSkeleton(page, "Loading orders"); } finally { release(); }
    // The app retains React Query's default three retries (1s + 2s + 4s backoff).
    await expect(page.getByRole("status", { name: "Loading orders" })).toHaveCount(0, { timeout: 15_000 });
    await expect(page.getByText(/could not|failed|unavailable/i).first()).toBeVisible();
  });
}
