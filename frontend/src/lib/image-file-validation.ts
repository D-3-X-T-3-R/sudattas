export function validateProductImages(files: File[]): string | null {
  if (files.length > 20) return "Choose up to 20 product images at a time.";
  if (files.some(file => !file.type.startsWith("image/"))) return "Choose image files only.";
  if (files.some(file => file.size > 10 * 1024 * 1024)) return "Each product image must be no larger than 10 MB.";
  return null;
}
