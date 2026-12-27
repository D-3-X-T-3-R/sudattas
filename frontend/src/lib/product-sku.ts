import { optionalRupeesInputToPaise } from "./money";

export const MAX_SKU_COST_PAISE = 9_999_000;
export const MAX_PRODUCT_CODE_LENGTH = 64;
// Retain existing alphanumeric codes; generated codes use INITIALS_HASH.
export const PRODUCT_CODE_PATTERN = /^(?:[A-Za-z0-9]{1,64}|[A-Za-z]{1,57}_[A-Za-z0-9]{6})$/;

/** Recover the saved manual code only from the known generated SKU format. */
export function productCodeFromSku(sku?: string | null): string {
  const code = sku?.trim().match(/^SDB_C\d{3,}_\d{4}_(.+)$/)?.[1] ?? "";
  return PRODUCT_CODE_PATTERN.test(code) ? code : "";
}

export function istTimestamp(now: Date): string {
  return new Date(now.getTime() + 330 * 60_000).toISOString().replace("Z", "+05:30");
}

/** SHA-256 fingerprint, encoded as six uppercase base-36 characters. */
export async function generateProductCode(name: string, description: string, now = new Date()): Promise<string> {
  const initials = (name.match(/[A-Za-z]+/g) ?? []).map(word => word[0]).join("").toUpperCase().slice(0, 57);
  if (!initials) throw new Error("Use at least one letter in the product name to generate its code.");
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(description + istTimestamp(now)));
  const fingerprint = new DataView(digest).getBigUint64(0);
  const hash = fingerprint.toString(36).toUpperCase().padStart(6, "0").slice(-6);
  return `${initials}_${hash}`;
}

/** Matches the backend format. The backend generates and persists the authoritative SKU. */
export function previewProductSku(categoryId: string, costRupees: string, productCode: string): string | null {
  const code = productCode.trim().toUpperCase();
  const cost = optionalRupeesInputToPaise(costRupees);
  if (!/^[1-9]\d*$/.test(categoryId) || cost === null || cost > MAX_SKU_COST_PAISE || !PRODUCT_CODE_PATTERN.test(code)) return null;
  const costCode = Math.ceil(cost / 1000).toString().padStart(4, "0");
  return `SDB_C${categoryId.padStart(3, "0")}_${costCode}_${code}`;
}
