"use client";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { TaxonomyManagerCard } from "@/components/admin/taxonomy-manager-card";
import { Switch } from "@/components/ui/switch";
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
    // Stays pending until the list has reloaded, so the switch never flicks back.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["admin", "categories"] }),
    onError: (error: Error) => showToast({ title: "Categories", description: error.message, variant: "error" }),
  });
  const allowsExchanges = (id: string) => exchange.isPending && exchange.variables.id === id
    ? exchange.variables.checked
    : !!categories.find((category) => category.categoryId === id)?.exchangeEligible;
  return <TaxonomyManagerCard title="Categories"
    queryKey={["admin", "categories"]} items={categories.map((category) => ({ id: category.categoryId, name: category.name }))}
    isLoading={query.isLoading} isError={query.isError} noun="category" namePlaceholder="e.g. Mens kurta"
    headerContent={<p className="mb-4 text-sm text-[var(--color-muted)]">Create and rename categories here. Move assigned products to another category before deleting a category.</p>}
    onCreate={createCategory} onUpdate={updateCategory}
    onDelete={async (id) => {
      await deleteCategory(id);
      void queryClient.invalidateQueries({ queryKey: ["admin", "sizes"] });
      void queryClient.invalidateQueries({ queryKey: ["admin", "products"] });
    }}
    renderItemActions={(item) => <label className="flex min-h-11 cursor-pointer items-center gap-2 text-xs text-[var(--color-muted)]">
      Exchanges
      <Switch aria-label={`Allow exchanges for ${item.name}`} checked={allowsExchanges(item.id)} className="has-disabled:opacity-100"
        disabled={exchange.isPending} onChange={(event) => exchange.mutate({ id: item.id, checked: event.target.checked })} />
    </label>} />;
}
