"use client";

import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Ruler } from "lucide-react";
import { TaxonomyManagerCard } from "@/components/admin/taxonomy-manager-card";
import { useToast } from "@/components/ui/toast";
import { createSize, deleteSize, fetchCategories, fetchSizes, updateSize } from "@/lib/admin-queries";

export function SizeManagerCard() {
  const [categoryId, setCategoryId] = useState("");
  const queryClient = useQueryClient();
  const { showToast } = useToast();
  const sizesQuery = useQuery({ queryKey: ["admin", "sizes"], queryFn: fetchSizes });
  const categoriesQuery = useQuery({ queryKey: ["admin", "categories"], queryFn: fetchCategories });
  const sizes = sizesQuery.data ?? [];
  const categories = categoriesQuery.data ?? [];
  const visibleSizes = sizes.filter((size) => (size.categoryId ?? "") === categoryId)
    .sort((a, b) => a.sizeName.localeCompare(b.sizeName, "en", { numeric: true }));
  const assignment = useMutation({
    mutationFn: async ({ id, category }: { id: string; category: string }) => {
      const size = sizes.find((item) => item.sizeId === id);
      if (!size) throw new Error("Size could not be found.");
      const updated = await updateSize(id, size.sizeName, category || null);
      if (!updated) throw new Error("Could not assign size category.");
    },
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["admin", "sizes"] });
      showToast({ title: "Sizes", description: "Size category updated.", variant: "success" });
    },
    onError: (error: Error) => showToast({ title: "Sizes", description: error.message, variant: "error" }),
  });
  const categoryOptions = <>
    <option value="">Shared sizes</option>
    {categories.map((category) => <option key={category.categoryId} value={category.categoryId}>{category.name}</option>)}
  </>;

  return <TaxonomyManagerCard title="Sizes" icon={<Ruler className="h-4 w-4 text-[var(--color-green)]" />}
    queryKey={["admin", "sizes"]} items={visibleSizes.map((size) => ({ id: size.sizeId, name: size.sizeName }))}
    isLoading={sizesQuery.isLoading || categoriesQuery.isLoading} isError={sizesQuery.isError || categoriesQuery.isError}
    noun="size" namePlaceholder="e.g. 32 or XL"
    headerContent={<div className="mb-4">
      <label htmlFor="sizes-category" className="mb-1.5 block text-sm font-medium">Category</label>
      <select id="sizes-category" value={categoryId} onChange={(event) => setCategoryId(event.target.value)}
        disabled={categoriesQuery.isLoading || categoriesQuery.isError}
        className="h-11 w-full rounded-lg border border-[var(--color-line)] bg-white px-3 text-sm">{categoryOptions}</select>
      <p className="mt-2 text-sm text-[var(--color-muted)]">Categories with their own sizes use that set. Other categories use shared sizes.</p>
    </div>}
    renderItemActions={(item) => <select aria-label={`Category for size ${item.name}`} value={categoryId}
      disabled={assignment.isPending} onChange={(event) => assignment.mutate({ id: item.id, category: event.target.value })}
      className="h-10 min-w-0 max-w-40 rounded-lg border border-[var(--color-line)] bg-white px-2 text-sm">{categoryOptions}</select>}
    onCreate={async (name) => {
      if (visibleSizes.some((size) => size.sizeName.trim().toLowerCase() === name.toLowerCase())) {
        throw new Error("This size already exists in the selected category.");
      }
      const created = await createSize(name, categoryId || null);
      if (!created) throw new Error("Could not create size.");
      return created;
    }}
    onUpdate={(id, name) => updateSize(id, name)} onDelete={deleteSize} />;
}
