import type { SizeRow } from "@/lib/admin-queries";

export function categorySizeOptions(categoryId: string, sizes: SizeRow[]) {
  const specific = categoryId ? sizes.filter((size) => size.categoryId === categoryId) : [];
  const choices = specific.length ? specific : sizes.filter((size) => !size.categoryId);
  return [...choices].sort((a, b) => a.sizeName.localeCompare(b.sizeName, "en", { numeric: true }));
}
