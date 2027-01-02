import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.route("**/api/products**", (route) => route.fulfill({ json: { products: [], error: null } }));
  await page.route("**/api/storefront-filters**", (route) =>
    route.fulfill({ json: { categories: [], moods: [], error: null } }));
});

test("videos stay off the initial network path", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  const videos: string[] = [];
  page.on("request", (request) => {
    if (/\.mp4(?:\?|$)/i.test(request.url())) videos.push(request.url());
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Heirloom weaves for the modern wardrobe" })).toBeVisible();
  expect(videos).toEqual([]);
});

test("wide desktop screens cap the content and keep the header and banner full width", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 912 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const photo = page.getByRole("img", { name: /Four models wearing/ });
  await expect(photo).toBeVisible();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  const content = page.locator("[data-storefront-elastic-content]");
  const header = page.locator("[data-storefront-header]");
  const banner = header.locator(".announcement-marquee").locator("..");
  const background = await page.locator("body").evaluate((node) => getComputedStyle(node).backgroundColor);
  const position = await photo.evaluate((node) => getComputedStyle(node).objectPosition);
  const reference = (await photo.boundingBox())!;
  await page.setViewportSize({ width: 2560, height: 912 });
  await expect.poll(async () => (await content.boundingBox())?.x).toBeCloseTo(320, 0);
  await expect.poll(async () => (await header.boundingBox())?.width).toBeCloseTo(2560, 0);
  await expect.poll(async () => (await banner.boundingBox())?.width).toBeCloseTo(2560, 0);
  await expect.poll(async () => (await photo.boundingBox())?.width).toBeCloseTo(reference.width, 0);
  await expect.poll(async () => (await photo.boundingBox())?.height).toBeCloseTo(reference.height, 0);
  await expect(page.locator("body")).toHaveCSS("background-color", background);
  await expect(photo).toHaveCSS("object-position", position);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(async () => (await content.boundingBox())?.width).toBeCloseTo(390, 0);
});

test("desktop hero scales the reference composition as a unit", async ({ page }) => {
  await page.setViewportSize({ width: 1537, height: 920 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  const heading = page.getByRole("heading", { name: "Heirloom weaves for the modern wardrobe" });
  await expect(heading).toBeVisible();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  for (const width of [1024, 1537, 1920]) {
    await page.setViewportSize({ width, height: 920 });
    await expect.poll(() => heading.evaluate((node) => {
      const copy = node.parentElement!;
      const card = copy.parentElement!.getBoundingClientRect();
      const button = copy.querySelector("button:last-child")!.getBoundingClientRect();
      return Math.abs(card.width / card.height - 1505 / 639) < 0.004 &&
        Math.abs(copy.getBoundingClientRect().width / (card.width - 2) - 0.3) < 0.002 &&
        Math.abs(parseFloat(getComputedStyle(node).fontSize) / card.width - 0.0445) < 0.0002 &&
        button.bottom <= card.bottom;
    })).toBe(true);
  }
});

test("desktop storefront rows show three cards and scroll in either direction", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  const items = Array.from({ length: 7 }, (_, index) => String(index + 1));
  await page.route("**/api/products**", (route) => route.fulfill({
    json: {
      products: items.map((id) => ({
        id, name: `Silk ${id}`, collection: `Category ${id}`,
        price: 2000, image: "/hero/hero_new.png", description: "Silk saree",
        stockQuantity: "2",
        ...(id === "1" ? { variantStock: [{ variantId: "1", sizeId: "1", sizeName: "Free Size", quantity: 0 }] } : {}),
      })),
    },
  }));
  await page.route("**/api/storefront-filters**", (route) => route.fulfill({
    json: {
      categories: items.map((id) => ({ categoryId: id, name: `Category ${id}`, thumbnailUrl: "/hero/hero_new.png" })),
      moods: items.map((id) => ({ moodId: id, moodName: `Mood ${id}`, thumbnailUrl: "/hero/hero_new.png" })),
      occasions: [],
    },
  }));
  await page.goto("/");
  for (const label of ["Categories", "Moods", "Featured products"]) {
    const row = page.getByRole("group", { name: label, exact: true });
    const next = page.getByRole("button", { name: `Next ${label.toLowerCase()}` });
    const previous = page.getByRole("button", { name: `Previous ${label.toLowerCase()}` });
    await expect(row.locator(":scope > div")).toHaveCount(label === "Featured products" ? 6 : 7);
    const visibleCards = () => row.evaluate((node) => {
      const bounds = node.getBoundingClientRect();
      return Array.from(node.children, (card) => card.getBoundingClientRect())
        .filter((card) => card.left >= bounds.left - 1 && card.right <= bounds.right + 1).length;
    });
    await expect.poll(visibleCards).toBe(3);
    await expect(previous).toBeDisabled();
    await next.click();
    await expect.poll(() => row.evaluate((node) => node.scrollLeft)).toBeGreaterThan(0);
    await expect.poll(visibleCards).toBe(3);
    await previous.click();
    await expect(previous).toBeDisabled();
    await expect.poll(() => row.evaluate((node) => node.scrollLeft)).toBeLessThan(2);
    const cardCount = label === "Featured products" ? 6 : 7;
    for (let index = 1; index <= cardCount - 3; index += 1) {
      await next.click();
      await expect.poll(() => row.evaluate((node, index) => {
        const stride = (node.clientWidth + 20) / 3;
        return Math.abs(node.scrollLeft - Math.min(index * stride, node.scrollWidth - node.clientWidth));
      }, index)).toBeLessThan(2);
    }
    await expect(next).toBeDisabled();
    await expect(previous).toBeEnabled();
    await previous.click();
    await expect(next).toBeEnabled();
    await page.setViewportSize({ width: 1536, height: 800 });
    await expect(previous).toBeEnabled();
    await page.setViewportSize({ width: 1280, height: 800 });
  }
  const featured = page.getByRole("group", { name: "Featured products" });
  await expect(featured.getByRole("link", { name: "View Silk 1", exact: true })).toHaveCount(0);
  await expect(featured.getByRole("link", { name: "View Silk 7", exact: true })).toHaveCount(1);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByRole("button", { name: "Next categories" })).toBeHidden();
  await expect(page.getByRole("navigation", { name: "Categories carousel navigation" })).toBeVisible();
});

test("short landscape login fits and mobile navigation closes at the desktop breakpoint", async ({ page }) => {
  await page.setViewportSize({ width: 844, height: 390 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.getByRole("navigation", { name: "Mobile utilities" }).getByRole("button", { name: "Sign in" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const box = await dialog.boundingBox();
  expect(box!.y).toBeGreaterThanOrEqual(0);
  expect(box!.y + box!.height).toBeLessThanOrEqual(390);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Open menu" }).click();
  await expect(dialog).toBeVisible();
  await page.setViewportSize({ width: 1280, height: 720 });
  await expect(dialog).toHaveCount(0);
  await expect(page.locator("body")).not.toHaveCSS("overflow", "hidden");
});

test("consent and guest storage denials leave the storefront usable", async ({ page }) => {
  await page.addInitScript(() => {
    for (const method of ["getItem", "setItem", "removeItem"] as const) {
      const original = Storage.prototype[method];
      Object.defineProperty(Storage.prototype, method, {
        configurable: true,
        value(this: Storage, key: string, ...args: string[]) {
          if (key.startsWith("sudattas_")) throw new DOMException("Storage denied", "SecurityError");
          return Reflect.apply(original, this, [key, ...args]);
        },
      });
    }
  });
  await page.route("**/session/guest", (route) => route.fulfill({ json: { session_id: "memory-session" } }));
  await page.goto("/");
  await page.getByRole("button", { name: "Necessary only" }).click();
  await expect(page.getByRole("region", { name: "Cookie notice" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Shop New Arrivals" })).toBeVisible();
});
