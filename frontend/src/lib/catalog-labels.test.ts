import { isSareeCategory, normalizeCatalogLabel } from "./catalog-labels";

it("uses sentence case independently of the entered case", () => {
  expect(normalizeCatalogLabel("  mENS KURTA  ")).toBe("Mens kurta");
  expect(normalizeCatalogLabel("KANJIVARAM SILK")).toBe("Kanjivaram silk");
  expect(normalizeCatalogLabel("éTÉ")).toBe("Été");
  expect(normalizeCatalogLabel(null)).toBe("");
});

it("restricts the blouse-piece option to the saree category", () => {
  expect(isSareeCategory(" SAREES ")).toBe(true);
  expect(isSareeCategory("Saree")).toBe(true);
  expect(isSareeCategory("Blouses")).toBe(false);
});
