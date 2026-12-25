import { PRODUCT_FORM_SECTIONS, productErrorTarget, productSectionCompletion, variantProblem } from "../product-form-progress";
import type { AdminProductForm, AdminProductVariantRow } from "@/lib/schemas";

const form: AdminProductForm = {
  name: "Saree", description: "", priceRupees: "1500", costPriceRupees: "0", categoryId: "1", sku: "SKU_1", slug: "saree",
  careInstructions: "Hand Wash",
};
const variant: AdminProductVariantRow = {
  sizeId: "1", colorId: "", additionalPricePaise: "50", quantityAvailable: "3", reorderLevel: "1",
};

it("orders the creation steps as requested and marks only valid sections complete", () => {
  expect(PRODUCT_FORM_SECTIONS.map((section) => section.id)).toEqual(["photos", "basics", "stock", "details", "moods"]);
  expect(productSectionCompletion(form, [variant], 1, 1)).toEqual({ photos: true, basics: true, stock: true, details: true, moods: true });
  expect(productSectionCompletion({ ...form, sku: "", priceRupees: "0" }, [], 0, 0)).toEqual({ photos: false, basics: false, stock: false, details: false, moods: false });
});

it("does not mark invalid or duplicate variants complete", () => {
  expect(variantProblem([{ ...variant, quantityAvailable: "1.5" }])?.selector).toContain("quantity");
  expect(variantProblem([{ ...variant, reorderLevel: "-1" }])?.selector).toContain("reorder level");
  expect(variantProblem([{ ...variant, additionalPricePaise: "abc" }])?.selector).toContain("extra price");
  expect(variantProblem([variant, variant])?.message).toContain("duplicate");
  expect(productSectionCompletion(form, [variant, variant], 1, 0).stock).toBe(false);
});

it("maps structured and server-side errors to the correct fields and sections", () => {
  expect(productErrorTarget(Object.assign(new Error("Invalid input"), { fieldErrors: { category_id: "Select a category" } })))
    .toMatchObject({ section: "basics", field: "categoryId", selector: '[name="categoryId"]' });
  expect(productErrorTarget(new Error("SKU already exists. Enter a unique SKU."))).toMatchObject({ section: "details", field: "productCode" });
  expect(productErrorTarget(new Error("Image upload failed"))).toMatchObject({ section: "photos" });
  expect(productErrorTarget(new Error("Stock and reorder level must be non-negative"))).toMatchObject({ section: "stock" });
  expect(productErrorTarget(new Error("Network unavailable"))).toBeNull();
  expect(productErrorTarget(Object.assign(new Error("Invalid selection"), { fieldErrors: { "variants[2].color_id": "Color no longer exists" } })))
    .toMatchObject({ section: "stock", selector: '[aria-label="Variant 3 color"]' });
});
