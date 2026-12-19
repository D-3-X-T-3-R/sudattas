"use client";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Tags } from "lucide-react";
import { TaxonomyManagerCard } from "@/components/admin/taxonomy-manager-card";
import { useToast } from "@/components/ui/toast";
import { fetchCategories } from "@/lib/admin-queries";
import { createCategory, deleteCategory, updateCategory } from "@/lib/admin-category-queries";

export function CategoryManagerCard() {
  const queryClient = useQueryClient();
  const { showToast } = useToast();
  const query = useQuery({ queryKey: ["admin", "categories"], queryFn: fetchCategories });
  const categories = query.data ?? [];
  const exchange = useMutation({
    mutationFn: ({ id, checked }: { id: string; checked: boolean }) => {
      const category = categories.find((item) => item.categoryId === id);
      if (!category) throw new Error("Category could not be found.");
      return updateCategory(id, category.name, checked);
    },
    onSuccess: () => { void queryClient.invalidateQueries({ queryKey: ["admin", "categories"] }); },
    onError: (error: Error) => showToast({ title: "Categories", description: error.message, variant: "error" }),
  });
  return <TaxonomyManagerCard title="Categories" icon={<Tags className="h-4 w-4 text-[var(--color-green)]" />}
    queryKey={["admin", "categories"]} items={categories.map((category) => ({ id: category.categoryId, name: category.name }))}
    isLoading={query.isLoading} isError={query.isError} noun="category" namePlaceholder="e.g. Mens kurta"
    headerContent={<p className="mb-4 text-sm text-[var(--color-muted)]">Create and rename categories here. Move assigned products to another category before deleting a category.</p>}
    onCreate={createCategory} onUpdate={updateCategory}
    onDelete={async (id) => {
      await deleteCategory(id);
      void queryClient.invalidateQueries({ queryKey: ["admin", "sizes"] });
      void queryClient.invalidateQueries({ queryKey: ["admin", "products"] });
    }}
    renderItemActions={(item) => <label className="flex items-center gap-2 text-xs text-[var(--color-muted)]">
      <input type="checkbox" aria-label={`Allow exchanges for ${item.name}`} checked={!!categories.find((category) => category.categoryId === item.id)?.exchangeEligible}
        disabled={exchange.isPending} onChange={(event) => exchange.mutate({ id: item.id, checked: event.target.checked })} />
      Exchanges
    </label>} />;
}
