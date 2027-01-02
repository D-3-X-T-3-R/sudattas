import { z } from "zod";
import { MAX_SKU_COST_PAISE, PRODUCT_CODE_PATTERN } from "@/lib/product-sku";
import { rupeesInputToPaise } from "@/lib/money";
import { occasionValues, MAX_PRODUCT_OCCASIONS } from "@/lib/product-occasions";
import {
  BACKEND_MAX_META_DESCRIPTION_LEN,
  BACKEND_MAX_META_TITLE_LEN,
  BACKEND_MAX_QUANTITY_PER_ITEM,
  BACKEND_MAX_SKU_SLUG_LEN,
  rupeesInputSchema,
  costPriceInputSchema,
} from "@/lib/validation-schemas";

export const productSchema = z.object({
  id: z.string(),
  slug: z.string().optional(),
  name: z.string(),
  collection: z.string(),
  price: z.number(),
  pricePaise: z.number().int().nonnegative().optional(),
  /** Backend display string (e.g. "₹799.99"); use for display when set to avoid rounding. */
  priceFormatted: z.string().optional(),
  rating: z.number(),
  reviews: z.number().optional(),
  fabric: z.string(),
  weave: z.string().optional(),
  occasion: z.string(),
  occasions: z.array(z.string()).optional(),
  hasBlousePiece: z.boolean().nullable().optional(),
  /** Inherited from the product's category; not a product-level override. */
  exchangeEligible: z.boolean().optional(),
  stockQuantity: z.string().nullable().optional(),
  /** The most pieces one order may hold, all sizes and colours together. Empty = no limit. */
  maxPerOrder: z.number().int().positive().nullable().optional(),
  description: z.string().max(10000, "Description must be at most 10000 characters"),
  careInstructions: z.string().optional(),
  /** Admin-set SEO overrides; storefront falls back to a name/description-based default when unset. */
  metaTitle: z.string().optional(),
  metaDescription: z.string().optional(),
  image: z.string(),
  hoverImage: z.string().optional(),
  /** All image URLs for gallery; when set, use instead of just image + hoverImage. */
  images: z.array(z.string()).optional(),
  imageAlt: z.string().optional(),
  /** Per-size stock from DB. Empty or absent = free size (no size selector). */
  variantStock: z
    .array(
      z.object({
        variantId: z.string().optional(),
        colorId: z.string().nullable().optional(),
        additionalPricePaise: z.string().nullable().optional(),
        sizeId: z.string(),
        sizeName: z.string(),
        quantity: z.number(),
      })
    )
    .optional(),
});

export const collectionSchema = z.object({
  key: z.string(),
  blurb: z.string(),
});

export const cartLineSchema = z.object({
  id: z.string(),
  product: productSchema,
  qty: z.number().int().min(1).max(BACKEND_MAX_QUANTITY_PER_ITEM),
  sizeName: z.string().optional().nullable(),
  unavailable: z.boolean().optional(),
});

export const paymentIntentSchema = z.object({
  intentId: z.string().optional(),
  razorpayOrderId: z.string(),
  razorpayKeyId: z.string(),
  orderId: z.string(),
  amountPaise: z.string(),
  currency: z.string(),
});

export const verifyRazorpayPayloadSchema = z.object({
  verified: z.boolean(),
  paymentIntent: z
    .object({
      status: z.string(),
    })
    .optional(),
});

export type Product = z.infer<typeof productSchema>;
export type Collection = z.infer<typeof collectionSchema>;
export type CartLine = z.infer<typeof cartLineSchema>;
export type PaymentIntent = z.infer<typeof paymentIntentSchema>;
export type VerifyRazorpayPayload = z.infer<typeof verifyRazorpayPayloadSchema>;

/* Admin: form and API shapes */
export const adminProductFormSchema = z.object({
  name: z.string().trim().min(1, "Name is required").max(255, "Name must be at most 255 characters"),
  description: z.string().max(10000, "Description must be at most 10000 characters"),
  priceRupees: rupeesInputSchema,
  costPriceRupees: costPriceInputSchema,
  categoryId: z.string().min(1, "Please select a category"),
  // Populated only for an existing product; new products use the manual product code.
  sku: z.string().trim().optional(),
  productCode: z.string().trim().max(64).optional(),
  slug: z
    .string()
    .trim()
    .regex(
      new RegExp(`^[A-Za-z0-9_-]{1,${BACKEND_MAX_SKU_SLUG_LEN}}$`),
      "Slug may only contain letters, numbers, hyphen and underscore"
    )
    .optional()
    .or(z.literal("")),
  fabric: z.string().optional(),
  weave: z.string().optional(),
  occasion: z.string().optional().refine(value => occasionValues(value).length <= MAX_PRODUCT_OCCASIONS, "Choose up to 20 occasions"),
  hasBlousePiece: z.boolean().optional(),
  careInstructions: z.string().trim().min(1, "Care instructions are required")
    .refine((value) => !value || value === "Dry Wash Only" || value === "Hand Wash", "Choose Dry Wash Only or Hand Wash"),
  productStatusId: z.string().optional(),
  maxPerOrder: z.string().trim()
    .regex(/^([1-9]\d{0,2})?$/, "Enter a whole number from 1 to 999, or leave it empty for no limit")
    .optional(),
  metaTitle: z
    .string()
    .max(BACKEND_MAX_META_TITLE_LEN, `SEO title must not exceed ${BACKEND_MAX_META_TITLE_LEN} characters`)
    .optional(),
  metaDescription: z
    .string()
    .max(
      BACKEND_MAX_META_DESCRIPTION_LEN,
      `SEO description must not exceed ${BACKEND_MAX_META_DESCRIPTION_LEN} characters`
    )
    .optional(),
}).superRefine((form, context) => {
  if (form.sku) return;
  const code = form.productCode ?? "";
  if (!code) context.addIssue({ code: "custom", path: ["productCode"], message: "Product code is required" });
  else if (!PRODUCT_CODE_PATTERN.test(code)) context.addIssue({ code: "custom", path: ["productCode"], message: "Use an alphanumeric code or INITIALS followed by an underscore and a six-character hash, up to 64 characters" });
  if (rupeesInputToPaise(form.costPriceRupees) > MAX_SKU_COST_PAISE) {
    context.addIssue({ code: "custom", path: ["costPriceRupees"], message: "A four-digit SKU cost code supports a cost price up to ₹99,990" });
  }
});
export const adminNewCategorySchema = z.object({ name: z.string().trim().min(1).max(128) });
export type AdminProductForm = z.infer<typeof adminProductFormSchema>;
export type AdminNewCategory = z.infer<typeof adminNewCategorySchema>;

/** One variant row for add-product form (size, color, extra price, initial stock) */
export interface AdminProductVariantRow {
  variantId?: string;
  sizeId: string;
  colorId?: string;
  additionalPricePaise: string;
  quantityAvailable: string;
  /** Stock when the product was opened for editing; absent on rows added in the form. */
  loadedQuantity?: string;
  reorderLevel?: string;
}

/** Attribute to link to product (existing attributeId or new name+value) */
export interface AdminProductAttributeRow {
  attributeId?: string;
  attributeName: string;
  attributeValue: string;
}
