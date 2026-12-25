import { finishProductPageTransition, navigateToProductWithTransition } from "./product-page-transition";
import type { Product } from "./schemas";

it("clears mobile transition layers when the destination has no gallery and storage is denied", async () => {
  const viewport = vi.spyOn(window, "innerWidth", "get").mockReturnValue(390);
  const storage = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("Storage unavailable", "QuotaExceededError");
  });
  const router = { push: vi.fn(), back: vi.fn() };
  const product = { id: "101", image: "/product.webp" } as Product;
  try {
    navigateToProductWithTransition(router, product, {
      imageSrc: product.image, transitionKey: "101", rect: { top: 10, left: 10, width: 100, height: 150 },
    });
    await Promise.resolve();
    expect(router.push).toHaveBeenCalledWith("/product/101");
    expect(document.getElementById("product-route-transition-backdrop")).not.toBeNull();
    await finishProductPageTransition(product.id);
    expect(document.getElementById("product-route-transition-backdrop")).toBeNull();
    expect(document.getElementById("product-route-transition-image")).toBeNull();
  } finally {
    storage.mockRestore();
    viewport.mockRestore();
  }
});
