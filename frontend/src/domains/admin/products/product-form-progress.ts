import { adminProductFormSchema, type AdminProductForm, type AdminProductVariantRow } from "@/lib/schemas";
import { MAX_MONEY_PAISE, optionalRupeesInputToPaise, rupeesInputToPaise } from "@/lib/money";

export type ProductFormSection = "photos" | "basics" | "stock" | "details" | "moods";
export const PRODUCT_FORM_SECTIONS: { id: ProductFormSection; label: string; fields: (keyof AdminProductForm)[] }[] = [
  { id: "photos", label: "Photos", fields: [] },
  { id: "basics", label: "Basic", fields: ["name", "description", "priceRupees", "costPriceRupees", "categoryId"] },
  { id: "stock", label: "Size & stock", fields: [] },
  { id: "details", label: "Details", fields: ["productCode", "slug", "fabric", "weave", "occasion", "careInstructions", "productStatusId", "maxPerOrder", "metaTitle", "metaDescription"] },
  { id: "moods", label: "Moods", fields: [] },
];

export const SECTION_FOR_PRODUCT_FIELD = Object.fromEntries(PRODUCT_FORM_SECTIONS.flatMap((section) =>
  section.fields.map((field) => [field, section.id]))) as Record<keyof AdminProductForm, ProductFormSection>;

export function findDuplicateVariantIndexes(variants: AdminProductVariantRow[]): Set<number> {
  const seen = new Map<string, number>();
  const duplicates = new Set<number>();
  variants.forEach((variant, index) => {
    if (!variant.sizeId.trim()) return;
    const key = `${variant.sizeId.trim()}::${variant.colorId?.trim() ?? ""}`;
    const first = seen.get(key);
    if (first === undefined) seen.set(key, index);
    else { duplicates.add(first); duplicates.add(index); }
  });
  return duplicates;
}

export function variantProblem(variants: AdminProductVariantRow[]): { message: string; selector: string } | null {
  if (!variants.length) return { message: "Add at least one variant with stock.", selector: "[data-add-variant]" };
  for (const [index, variant] of variants.entries()) {
    const selector = (field: string) => `[aria-label="Variant ${index + 1} ${field}"]`;
    if (!variant.sizeId.trim()) return { message: "Select a size for this variant.", selector: selector("size") };
    const quantity = Number(variant.quantityAvailable);
    if (!variant.quantityAvailable.trim() || !Number.isSafeInteger(quantity) || quantity < 0) {
      return { message: "Enter a non-negative whole number for stock quantity.", selector: selector("quantity") };
    }
    const reorder = variant.reorderLevel?.trim();
    if (reorder && (!Number.isSafeInteger(Number(reorder)) || Number(reorder) < 0)) {
      return { message: "Enter a non-negative whole number for reorder level.", selector: selector("reorder level") };
    }
    const extra = variant.additionalPricePaise.trim();
    if (extra && (optionalRupeesInputToPaise(extra) === null || rupeesInputToPaise(extra) > MAX_MONEY_PAISE)) {
      return { message: "Enter a valid extra price in rupees, with up to two decimal places.", selector: selector("extra price in rupees") };
    }
  }
  const duplicate = [...findDuplicateVariantIndexes(variants)][0];
  return duplicate == null ? null : {
    message: "Remove or change duplicate size/color combinations before saving.",
    selector: `[aria-label="Variant ${duplicate + 1} size"]`,
  };
}

export function productSectionCompletion(form: AdminProductForm, variants: AdminProductVariantRow[], photos: number, moods: number) {
  const parsed = adminProductFormSchema.safeParse(form);
  const invalid = new Set(parsed.success ? [] : parsed.error.issues.map((issue) => issue.path[0]));
  const valid = (id: ProductFormSection) => PRODUCT_FORM_SECTIONS.find((section) => section.id === id)!.fields.every((field) => !invalid.has(field));
  return {
    photos: photos > 0,
    basics: valid("basics") && rupeesInputToPaise(form.priceRupees) > 0,
    stock: variantProblem(variants) === null,
    details: valid("details"),
    moods: moods > 0,
  };
}

const fieldAliases: Record<string, keyof AdminProductForm> = {
  product_code: "productCode", sku: "productCode",
  cost_price_paise: "costPriceRupees", costPricePaise: "costPriceRupees", cost: "costPriceRupees",
  price: "priceRupees", price_paise: "priceRupees", pricePaise: "priceRupees", category_id: "categoryId",
  care_instructions: "careInstructions", meta_title: "metaTitle", meta_description: "metaDescription", product_status_id: "productStatusId",
  max_per_order: "maxPerOrder",
};

export function productFieldTarget(field: string) {
  const normalized = fieldAliases[field] ?? field as keyof AdminProductForm;
  const section = SECTION_FOR_PRODUCT_FIELD[normalized];
  return section ? { field: normalized, section, selector: `[name="${normalized}"]` } : null;
}

export function productErrorTarget(error: Error & { fieldErrors?: Record<string, string> | null }) {
  for (const [field, message] of Object.entries(error.fieldErrors ?? {})) {
    const target = productFieldTarget(field);
    if (target) return { ...target, message };
    const variant = field.match(/variants(?:\.|\[)(\d+)\]?\.(.+)/i);
    if (variant) {
      const control = /quantity/i.test(variant[2]) ? "quantity" : /reorder/i.test(variant[2]) ? "reorder level"
        : /price/i.test(variant[2]) ? "extra price in rupees" : /color/i.test(variant[2]) ? "color" : "size";
      return { section: "stock" as const, selector: `[aria-label="Variant ${Number(variant[1]) + 1} ${control}"]`, message };
    }
    if (/photo|image/i.test(field)) return { section: "photos" as const, selector: "[data-product-photo-picker]", message };
    if (/mood/i.test(field)) return { section: "moods" as const, selector: "input, select, button", message };
  }
  const message = error.message;
  for (const [pattern, field] of [
    [/maximum per order/i, "maxPerOrder"],
    [/cost[_ ]?price|cost_price_paise/i, "costPriceRupees"],
    [/\bsku\b|product[_ ]?code/i, "productCode"], [/\bslug\b/i, "slug"], [/meta[_ ]?title|seo title/i, "metaTitle"],
    [/meta[_ ]?description|seo description/i, "metaDescription"], [/care[_ ]?instructions/i, "careInstructions"],
    [/\bcategory\b/i, "categoryId"], [/\bfabric\b/i, "fabric"], [/\bweave\b/i, "weave"], [/\boccasions?\b/i, "occasion"],
    [/\bname\b/i, "name"], [/\bdescription\b/i, "description"],
  ] as const) {
    if (pattern.test(message)) return { ...productFieldTarget(field)!, message };
  }
  if (/photo|image|upload/i.test(message)) return { section: "photos" as const, selector: "[data-product-photo-picker]", message };
  if (/reorder|quantity|stock|variant|size|color|additional.price/i.test(message)) {
    const control = /reorder/i.test(message) ? "reorder level" : /additional.price/i.test(message) ? "extra price in rupees"
      : /quantity|stock/i.test(message) ? "quantity" : /color/i.test(message) ? "color" : "size";
    return { section: "stock" as const, selector: `[aria-label="Variant 1 ${control}"]`, message };
  }
  if (/price|amount/i.test(message)) return { ...productFieldTarget("priceRupees")!, message };
  if (/mood/i.test(message)) return { section: "moods" as const, selector: "input, select, button", message };
  return null;
}
