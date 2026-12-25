import { adminProductFormSchema } from "@/lib/schemas";
import { costPriceInputSchema } from "@/lib/validation-schemas";

it.each(["0", "550", "1250.50", "12000"])("accepts cost price %s", value => {
  expect(costPriceInputSchema.safeParse(value).success).toBe(true);
});
it.each(["", " ", "-1", "550.123", "999999999"])("rejects missing or invalid cost price %s", value => {
  expect(costPriceInputSchema.safeParse(value).success).toBe(false);
});

describe("Admin product editor schema", () => {
  it("accepts valid product form input", () => {
    const parsed = adminProductFormSchema.safeParse({
      name: "Test Product",
      description: "Good product",
      priceRupees: "1299.00", costPriceRupees: "0",
      categoryId: "1",
      sku: "SKU_123",
      slug: "test-product",
      fabric: "Cotton",
      weave: "Handloom",
      occasion: "Festive",
      hasBlousePiece: true,
      careInstructions: "Dry Wash Only",
      productStatusId: "2",
    });

    expect(parsed.success).toBe(true);
  });

  it("rejects invalid price and invalid slug", () => {
    const parsed = adminProductFormSchema.safeParse({
      name: "Test Product",
      description: "Good product",
      priceRupees: "0", costPriceRupees: "0",
      categoryId: "1",
      sku: "SKU_123",
      slug: "bad slug with spaces",
      fabric: "Cotton",
      weave: "Handloom",
      occasion: "Festive",
      hasBlousePiece: true,
      careInstructions: "Hand Wash",
      productStatusId: "2",
    });

    expect(parsed.success).toBe(false);
  });

  it("requires a product code and care instructions even if the fields contain spaces", () => {
    const parsed = adminProductFormSchema.safeParse({
      name: "Test Product",
      description: "",
      priceRupees: "1299", costPriceRupees: "0",
      categoryId: "1",
      sku: "  ",
      careInstructions: "  ",
    });

    expect(parsed.success).toBe(false);
    if (!parsed.success) {
      expect(parsed.error.flatten().fieldErrors.productCode).toContain("Product code is required");
      expect(parsed.error.flatten().fieldErrors.careInstructions).toContain("Care instructions are required");
    }
  });
});
