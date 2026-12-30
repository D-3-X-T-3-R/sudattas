"use client";

import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { SizeManagerCard } from "@/components/admin/size-manager-card";
import { CategoryManagerCard } from "@/components/admin/category-manager-card";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTabButton, AdminTabStrip } from "@/components/admin/admin-tab-strip";
import { TaxonomyManagerCard } from "@/components/admin/taxonomy-manager-card";
import { ShippingMethodsCard } from "@/components/admin/shipping-methods-card";
import { AbandonedCartSettingsCard } from "@/components/admin/abandoned-cart-settings-card";
import { BusinessSettingsCard } from "@/components/admin/business-settings-card";
import {
  fetchColors,
  createColor,
  updateColor,
  deleteColor,
  fetchFabrics,
  createFabric,
  updateFabric,
  deleteFabric,
  fetchWeaves,
  createWeave,
  updateWeave,
  deleteWeave,
  fetchOccasions,
  createOccasion,
  updateOccasion,
  deleteOccasion,
} from "@/lib/admin-queries";
import { fetchUserRoles, createUserRole, updateUserRole, deleteUserRole } from "@/lib/admin-roles";

const SECTIONS = [
  { id: "store", label: "Store" },
  { id: "products", label: "Product options" },
  { id: "delivery", label: "Delivery" },
  { id: "emails", label: "Cart emails" },
  { id: "staff", label: "Staff roles" },
] as const;

export default function AdminSettingsPage() {
  const [section, setSection] = useState<(typeof SECTIONS)[number]["id"]>("store");
  const colorsQuery = useQuery({ queryKey: ["admin", "colors"], queryFn: fetchColors });
  const fabricsQuery = useQuery({ queryKey: ["admin", "fabrics"], queryFn: fetchFabrics });
  const weavesQuery = useQuery({ queryKey: ["admin", "weaves"], queryFn: fetchWeaves });
  const occasionsQuery = useQuery({ queryKey: ["admin", "occasions"], queryFn: fetchOccasions });
  const rolesQuery = useQuery({ queryKey: ["admin", "roles"], queryFn: fetchUserRoles });

  return (
    <AdminPageShell>
      <AdminTabStrip activeId={section} role="group" aria-label="Settings sections">
        {SECTIONS.map(({ id, label }) => (
          <AdminTabButton key={id} tabId={id} active={section === id} onClick={() => setSection(id)}>{label}</AdminTabButton>
        ))}
      </AdminTabStrip>

      {/* Sections stay mounted so switching never discards an unsaved change. */}
      <div hidden={section !== "store"}><BusinessSettingsCard /></div>
      <div hidden={section !== "products"}><div className="grid items-start gap-5 lg:grid-cols-2 lg:gap-6">
        <CategoryManagerCard />
        <SizeManagerCard />

        <TaxonomyManagerCard
          title="Colors"
          queryKey={["admin", "colors"]}
          items={colorsQuery.data?.map((c) => ({ id: c.colorId, name: c.colorName })) ?? []}
          isLoading={colorsQuery.isLoading}
          isError={colorsQuery.isError}
          noun="color"
          namePlaceholder="e.g. Maroon"
          onCreate={(name) => createColor(name)}
          onUpdate={(id, name) => updateColor(id, name)}
          onDelete={(id) => deleteColor(id)}
        />

        <TaxonomyManagerCard
          title="Fabrics"
          queryKey={["admin", "fabrics"]}
          items={fabricsQuery.data?.map((f) => ({ id: f.fabricId, name: f.fabricName })) ?? []}
          isLoading={fabricsQuery.isLoading}
          isError={fabricsQuery.isError}
          noun="fabric"
          namePlaceholder="e.g. Kanjivaram Silk"
          onCreate={(name) => createFabric(name)}
          onUpdate={(id, name) => updateFabric(id, name)}
          onDelete={(id) => deleteFabric(id)}
        />

        <TaxonomyManagerCard
          title="Weaves"
          queryKey={["admin", "weaves"]}
          items={weavesQuery.data?.map((w) => ({ id: w.weaveId, name: w.weaveName })) ?? []}
          isLoading={weavesQuery.isLoading}
          isError={weavesQuery.isError}
          noun="weave"
          namePlaceholder="e.g. Jamdani"
          onCreate={(name) => createWeave(name)}
          onUpdate={(id, name) => updateWeave(id, name)}
          onDelete={(id) => deleteWeave(id)}
        />

        <TaxonomyManagerCard
          title="Occasions"
          queryKey={["admin", "occasions"]}
          items={occasionsQuery.data?.map((o) => ({ id: o.occasionId, name: o.occasionName })) ?? []}
          isLoading={occasionsQuery.isLoading}
          isError={occasionsQuery.isError}
          noun="occasion"
          namePlaceholder="e.g. Wedding"
          onCreate={(name) => createOccasion(name)}
          onUpdate={(id, name) => updateOccasion(id, name)}
          onDelete={(id) => deleteOccasion(id)}
        />
      </div></div>
      <div hidden={section !== "delivery"}><ShippingMethodsCard /></div>
      <div hidden={section !== "emails"} className="max-w-2xl"><AbandonedCartSettingsCard /></div>
      <div hidden={section !== "staff"} className="max-w-2xl">
        <TaxonomyManagerCard
          title="Staff roles"
          queryKey={["admin", "roles"]}
          items={rolesQuery.data?.map((r) => ({ id: r.roleId, name: r.roleName })) ?? []}
          isLoading={rolesQuery.isLoading}
          isError={rolesQuery.isError}
          noun="role"
          namePlaceholder="e.g. Fulfilment Staff"
          onCreate={(name) => createUserRole(name)}
          onUpdate={(id, name) => updateUserRole(id, name)}
          onDelete={(id) => deleteUserRole(id)}
        />
      </div>
    </AdminPageShell>
  );
}
