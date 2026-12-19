import { adminProductFormSchema } from "@/lib/schemas";

describe("Admin product editor schema", () => {
  it("accepts valid product form input", () => {
    const parsed = adminProductFormSchema.safeParse({
      name: "Test Product",
      description: "Good product",
      priceRupees: "1299.00",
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
      priceRupees: "0",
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

  it("requires a SKU and care instructions even if the fields contain spaces", () => {
    const parsed = adminProductFormSchema.safeParse({
      name: "Test Product",
      description: "",
      priceRupees: "1299",
      categoryId: "1",
      sku: "  ",
      careInstructions: "  ",
    });

    expect(parsed.success).toBe(false);
    if (!parsed.success) {
      expect(parsed.error.flatten().fieldErrors.sku).toContain("SKU is required");
      expect(parsed.error.flatten().fieldErrors.careInstructions).toContain("Care instructions are required");
    }
  });
});
