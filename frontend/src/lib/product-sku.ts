import { optionalRupeesInputToPaise } from "./money";

export const MAX_SKU_COST_PAISE = 9_999_000;
export const MAX_PRODUCT_CODE_LENGTH = 64;
export const PRODUCT_CODE_PATTERN = /^[A-Za-z0-9]{1,64}$/;

/** Matches the backend format. The backend generates and persists the authoritative SKU. */
export function previewProductSku(categoryId: string, costRupees: string, productCode: string): string | null {
  const code = productCode.trim().toUpperCase();
  const cost = optionalRupeesInputToPaise(costRupees);
  if (!/^[1-9]\d*$/.test(categoryId) || cost === null || cost > MAX_SKU_COST_PAISE || !PRODUCT_CODE_PATTERN.test(code)) return null;
  const costCode = Math.ceil(cost / 1000).toString().padStart(4, "0");
  return `SDB_C${categoryId.padStart(3, "0")}_${costCode}_${code}`;
}
