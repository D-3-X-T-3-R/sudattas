import { selectedVariantProduct, productWithVariantPrice } from "./variant-price";
import type { Product } from "./schemas";

const product = {
  price: 1000, pricePaise: 100000,
  variantStock: [
    { variantId: "1", sizeName: "32", additionalPricePaise: "0" },
    { variantId: "2", sizeName: "34", additionalPricePaise: "12550" },
  ],
} as Product;

describe("variant price", () => {
  it("adds the selected variant surcharge in paise", () => {
    expect(selectedVariantProduct(product, "34")).toMatchObject({ price: 1125.5, pricePaise: 112550 });
    expect(product.pricePaise).toBe(100000);
  });
  it("uses the cart variant ID rather than the first size", () => {
    expect(productWithVariantPrice(product, "2").pricePaise).toBe(112550);
    expect(productWithVariantPrice(product, "1").pricePaise).toBe(100000);
  });
  it("applies a surcharge for free-size products", () => {
    expect(selectedVariantProduct({ ...product, variantStock: [product.variantStock![1]] }, null).pricePaise).toBe(112550);
  });
});
