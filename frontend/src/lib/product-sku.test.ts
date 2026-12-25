import { previewProductSku } from "./product-sku";

it.each([
  ["500", "0050"], ["550", "0055"], ["551", "0056"], ["550.01", "0056"],
  ["1250.50", "0126"], ["12000", "1200"], ["0", "0000"], ["99990", "9999"],
])("generates the agreed rounded-up cost code for ₹%s", (cost, code) => {
  expect(previewProductSku("3", cost, " a1042 ")).toBe(`SDB_C003_${code}_A1042`);
});

it("rejects missing data, non-alphanumeric codes and a fifth cost-code digit", () => {
  for (const [category, cost, code] of [["", "550", "A"], ["0", "550", "A"], ["3", "", "A"], ["3", "550", "A_B"], ["3", "99990.01", "A"], ["3", "550", "A".repeat(65)]]) {
    expect(previewProductSku(category, cost, code)).toBeNull();
  }
});
