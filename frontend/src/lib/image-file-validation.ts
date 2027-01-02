/** The server accepts only these types too. */
export const PRODUCT_IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp", "image/avif"];

export function validateProductImages(files: File[]): string | null {
  if (files.length > 20) return "Choose up to 20 product images at a time.";
  if (files.some(file => !PRODUCT_IMAGE_TYPES.includes(file.type))) return "Choose image files only: JPEG, PNG, WebP or AVIF.";
  if (files.some(file => file.size > 10 * 1024 * 1024)) return "Each product image must be no larger than 10 MB.";
  return null;
}
