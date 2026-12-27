// @vitest-environment node
import { generateProductCode, istTimestamp, previewProductSku, productCodeFromSku } from "./product-sku";

it("extracts only known saved product codes without guessing legacy SKU suffixes", () => {
  expect(productCodeFromSku("SDB_C003_0056_A1042")).toBe("A1042");
  expect(productCodeFromSku("SDB_C1001_0000_NEW42")).toBe("NEW42");
  expect(productCodeFromSku("SDB_C003_0056_ISK_AB12CD")).toBe("ISK_AB12CD");
  expect(productCodeFromSku("KURTI_5")).toBe("");
  expect(productCodeFromSku(null)).toBe("");
});

it("appends the full generated code, including its underscore, to the SKU", () => {
  expect(previewProductSku("3", "550", "ISK_AB12CD")).toBe("SDB_C003_0055_ISK_AB12CD");
});

it("formats the timestamp in IST independently of the machine timezone", () => {
  expect(istTimestamp(new Date("2026-12-27T14:05:06.789Z"))).toBe("2026-12-27T19:35:06.789+05:30");
  expect(istTimestamp(new Date("2026-12-27T20:30:00.000Z"))).toBe("2026-12-28T02:00:00.000+05:30");
});

it("generates initials and a deterministic six-character hash from description plus IST time", async () => {
  const now = new Date("2026-12-27T14:05:06.789Z");
  const code = await generateProductCode("Ivory Silk Kurti", "Soft cotton.", now);
  expect(code).toBe("ISK_2JULER");
  expect(code).toMatch(/^ISK_[A-Z0-9]{6}$/);
  expect(await generateProductCode("Cotton kurti", "Soft cotton.", now)).toBe(`CK_${code.split("_")[1]}`);
  expect(await generateProductCode("Ivory Silk Kurti", "Different fabric.", now)).not.toBe(code);
  expect(await generateProductCode("Ivory Silk Kurti", "Soft cotton.", new Date(now.getTime() + 1))).not.toBe(code);
});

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
