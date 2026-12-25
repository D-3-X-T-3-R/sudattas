import { gqlAdmin } from "@/lib/graphql-client";
import { normalizeCatalogLabel } from "@/lib/catalog-labels";
import type { CategoryRow } from "@/lib/graphql-types";

export async function createCategory(name: string): Promise<CategoryRow> {
  const data = await gqlAdmin<{ createCategory?: CategoryRow[] }>(
    `mutation CreateCategory($category: NewCategory!) { createCategory(category: $category) { categoryId name exchangeEligible } }`,
    { category: { name: normalizeCatalogLabel(name) } }
  );
  const category = data?.createCategory?.[0];
  if (!category) throw new Error("Could not create category.");
  return category;
}

export async function updateCategory(categoryId: string, name: string, exchangeEligible?: boolean): Promise<CategoryRow> {
  const data = await gqlAdmin<{ updateCategory?: CategoryRow[] }>(
    `mutation UpdateCategory($category: CategoryMutation!) { updateCategory(category: $category) { categoryId name exchangeEligible } }`,
    { category: { categoryId, name: normalizeCatalogLabel(name), exchangeEligible } }
  );
  const category = data?.updateCategory?.[0];
  if (!category) throw new Error("Could not update category.");
  return category;
}

export async function deleteCategory(categoryId: string): Promise<void> {
  const data = await gqlAdmin<{ deleteCategory?: CategoryRow[] }>(
    `mutation DeleteCategory($categoryId: String!) { deleteCategory(categoryId: $categoryId) { categoryId } }`,
    { categoryId }
  );
  if (!data?.deleteCategory?.length) throw new Error("Category was not deleted. Please retry.");
}
