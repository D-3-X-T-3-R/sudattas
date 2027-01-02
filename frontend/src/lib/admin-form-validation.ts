import { z } from "zod";
import { addressInputSchema, phoneSchema } from "./validation-schemas";
import { MAX_MONEY_PAISE, RUPEES_INPUT_REGEX, rupeesInputToPaise } from "./money";

export function validatedRupeesToPaise(value: string, label = "Amount", allowZero = false): number {
  const clean = value.trim();
  const paise = rupeesInputToPaise(clean);
  if (!clean || !RUPEES_INPUT_REGEX.test(clean) || !Number.isSafeInteger(paise) || paise > MAX_MONEY_PAISE || paise < (allowZero ? 0 : 1))
    throw new Error(`${label} must be ${allowZero ? "zero or " : ""}a positive amount with at most 2 decimal places, up to ₹21,474,836.47`);
  return paise;
}

export function validatedWholeNumber(value: string, label: string, min = 1, max = 2_147_483_647): number {
  const number = Number(value);
  if (!/^-?\d+$/.test(value.trim()) || !Number.isSafeInteger(number) || number < min || number > max)
    throw new Error(`${label} must be a whole number between ${min} and ${max}`);
  return number;
}

const id = z.string().trim().min(1, "Select a valid record").max(128);
export const catalogNameSchema = z.string().trim().min(1, "Name is required").max(128, "Name must be at most 128 characters");
const text = (label: string, max: number) => z.string().trim().min(1, `${label} is required`).max(max, `${label} must be at most ${max} characters`);
const integer = (label: string, min: number, max = 2_147_483_647) => z.string().trim()
  .regex(/^-?\d+$/, `${label} must be a whole number`)
  .refine(value => Number.isSafeInteger(Number(value)) && Number(value) >= min && Number(value) <= max,
    `${label} must be between ${min} and ${max}`);
const money = (min = 0) => integer("Amount in paise", min, MAX_MONEY_PAISE);
const dateTime = z.string().refine(value => Boolean(value.trim()) && Number.isFinite(Date.parse(value)), "Enter a valid date and time");
const optionalText = (label: string, max: number) => z.string().trim().max(max, `${label} must be at most ${max} characters`).optional();
const transaction = z.object({ userId: id, amountPaise: money(1), type: text("Transaction type", 128) });
const shippingMethod = z.object({ methodName: text("Shipping method", 128), costPaise: money(), estimatedDeliveryTime: text("Estimated delivery time", 255) });
const shipment = z.object({ orderId: id, awbCode: text("Tracking number", 128).regex(/^[a-zA-Z0-9_-]+$/, "Tracking number can contain letters, digits, hyphens and underscores"), carrier: text("Carrier", 128) });
const orderLine = z.object({ variantId: id, quantity: integer("Quantity", 1, 999), pricePaise: money(1) });
const couponBase = z.object({
  code: z.string().trim().min(1, "Coupon code is required").max(64).regex(/^[A-Za-z0-9_-]+$/, "Coupon code can contain letters, digits, hyphens and underscores"),
  discountType: z.enum(["percentage", "fixed_amount"]),
  discountValue: z.number().int().positive().max(MAX_MONEY_PAISE),
  minOrderValuePaise: z.number().int().min(0).max(MAX_MONEY_PAISE).nullish(),
  maxDiscountPaise: z.number().int().positive().max(MAX_MONEY_PAISE).nullish(),
  usageLimit: z.number().int().positive().max(2_147_483_647).nullish(),
  maxUsesPerCustomer: z.number().int().positive().max(2_147_483_647).nullish(),
  firstOrderOnly: z.boolean().optional(),
  minDeliveredOrders: z.number().int().positive().max(1000).nullish(),
  startsAt: dateTime,
  endsAt: dateTime.nullish(),
});
export const couponInputSchema = couponBase.superRefine((value, ctx) => {
  if (value.discountType === "percentage" && value.discountValue > 100)
    ctx.addIssue({ code: "custom", path: ["discountValue"], message: "Percentage discount must be between 1 and 100" });
  if (value.discountType !== "percentage" && value.maxDiscountPaise != null)
    ctx.addIssue({ code: "custom", path: ["maxDiscountPaise"], message: "A maximum discount applies only to percentage coupons" });
  if (value.firstOrderOnly && value.minDeliveredOrders != null)
    ctx.addIssue({ code: "custom", path: ["minDeliveredOrders"], message: "A coupon can be for first orders or for loyal customers, not both" });
  if (value.endsAt && Date.parse(value.endsAt) <= Date.parse(value.startsAt))
    ctx.addIssue({ code: "custom", path: ["endsAt"], message: "End date must be after the start date" });
});

export const campaignInputSchema = z.object({
  subject: text("Subject", 255), bodyText: text("Message", 50_000),
  ctaLabel: optionalText("Button text", 80), ctaUrl: optionalText("Button link", 2048),
}).superRefine((value, ctx) => {
  if (Boolean(value.ctaLabel) !== Boolean(value.ctaUrl))
    ctx.addIssue({ code: "custom", path: ["ctaUrl"], message: "Provide both button text and a button link, or leave both empty" });
  if (value.ctaUrl) {
    try {
      const url = new URL(value.ctaUrl);
      if (!["http:", "https:"].includes(url.protocol)) throw new Error("protocol");
    } catch {
      ctx.addIssue({ code: "custom", path: ["ctaUrl"], message: "Button link must be a valid http or https URL" });
    }
  }
});

const schemas: Record<string, z.ZodType> = {
  NewShippingAddress: addressInputSchema.extend({ userId: id, isDefault: z.boolean().optional() }),
  UpdateUserInput: z.object({ userId: id, fullName: text("Full name", 255).optional(), address: optionalText("Address", 500), phone: phoneSchema.optional() }),
  NewTransaction: transaction,
  TransactionMutation: transaction.partial().extend({ transactionId: id }),
  NewRefund: z.object({ orderId: id, gatewayRefundId: text("Gateway refund ID", 128), amountPaise: money(1), currency: z.string().regex(/^[A-Z]{3}$/).optional() }),
  NewShippingMethod: shippingMethod,
  ShippingMethodMutation: shippingMethod.partial().extend({ methodId: id }),
  CreateCouponInput: couponInputSchema,
  UpdateCouponInput: z.object({ couponId: id, status: z.enum(["active", "inactive"]).optional(),
    usageLimit: z.number().int().min(0).max(2_147_483_647).nullish(), maxUsesPerCustomer: z.number().int().min(0).max(2_147_483_647).nullish(),
    endsAt: z.union([z.literal(""), dateTime]).nullish() }),
  SendNewsletterCampaignInput: campaignInputSchema,
  UpdateAbandonedCartSettingsInput: z.object({ enabled: z.boolean().optional(), delayHours: integer("Delay hours", 1, 8760).optional(), pollIntervalSec: integer("Poll interval", 60, 31_536_000).optional() }),
  NewOrderEvent: z.object({ orderId: id, eventType: id, actorType: id, message: text("Note", 5000) }),
  UpdatePickupTargetInput: z.object({ orderId: id, pickupTargetAt: dateTime, reason: optionalText("Pickup reason", 500) }),
  NewShipment: shipment,
  UpdateShipment: shipment.partial().omit({ orderId: true }).extend({ shipmentId: id, status: text("Shipment status", 64).optional() }),
  AdminMarkOrderShippedInput: z.object({ orderId: id, awbCode: shipment.shape.awbCode.optional(), carrier: shipment.shape.carrier.optional() }),
  PlaceOrderAdminInput: z.object({ userId: id, shippingAddressId: id, paymentMethod: z.enum(["cod", "prepaid"]), lineItems: z.array(orderLine).min(1, "Add at least one item"), shippingMinor: money().optional(), allowOverLimit: z.boolean().optional() }),
  NewOrderDetails: z.object({ orderDetails: z.array(orderLine.extend({ orderId: id })).min(1) }),
  CreateOrderInput: z.object({ userId: id, shippingAddressId: id, statusId: id, totalAmountPaise: money(1), subtotalMinor: money(), shippingMinor: money(), grandTotalMinor: money(1), paymentMethod: z.enum(["cod", "prepaid"]) }),
  OrderMutation: z.object({ orderId: id, statusId: id.optional(), totalAmountPaise: money().optional(), shippingAddressId: id.optional() }),
  SetUserStatusInput: z.object({ userId: id, status: z.enum(["active", "inactive", "suspended"]) }),
  NewsletterSubscriberMutation: z.object({ subscriberId: id, email: z.email().max(254), unsubscribed: z.boolean() }),
  ProductImageMutation: z.object({ imageId: id, productId: id.optional() }),
  NewProductMoodMapping: z.object({ productId: id, moodId: id }),
  AdminMarkReturnReceivedInput: z.object({ returnId: id }),
  AdminMarkExchangeReceivedInput: z.object({ exchangeId: id }),
  AdminUpdateReturnStatusInput: z.object({ returnId: id, status: z.enum(["approved", "in_transit", "rejected", "cancelled"]), note: optionalText("Note", 500) }),
  AdminUpdateExchangeStatusInput: z.object({ exchangeId: id, status: z.enum(["approved", "in_transit", "rejected", "cancelled"]), note: optionalText("Note", 500) }),
  AdminUpdateReviewStatusInput: z.object({ reviewId: id, status: z.enum(["approved", "rejected", "pending"]) }),
  ScheduleExchangePickupInput: z.object({ exchangeId: id }),
  SyncExchangePickupInput: z.object({ exchangeId: id }),
  ResolveNeedsReviewInput: z.object({ orderId: id, resolution: z.enum(["paid", "cancelled", "refunded"]), actorId: id }),
  ResolveRefundAttemptNeedsReviewInput: z.object({ attemptId: id, resolution: z.enum(["retry", "mark_settled"]), actorId: id }),
  NewProductVariant: z.object({ productId: id, sizeId: id.optional(), colorId: id.optional(), additionalPricePaise: money().optional() }),
  ProductVariantMutation: z.object({ variantId: id, productId: id.optional(), sizeId: id.optional(), colorId: z.string().max(128).optional(), clearColor: z.boolean().optional(), additionalPricePaise: money().optional() }),
  NewInventoryItem: z.object({ variantId: id, quantityAvailable: integer("Stock quantity", 0), reorderLevel: integer("Reorder level", 0).optional() }),
  InventoryItemMutation: z.object({ inventoryId: id, quantityAvailable: integer("Stock quantity", 0).optional(), expectedQuantityAvailable: integer("Loaded stock quantity", 0).optional(), reorderLevel: integer("Reorder level", 0).optional() }),
  NewInventoryLog: z.object({ variantId: id, changeQuantity: integer("Stock change", -2_147_483_647).refine(value => Number(value) !== 0, "Stock change cannot be zero"), reason: text("Reason", 500) }),
};

for (const [type, field, record] of [
  ["Category", "name", "categoryId"], ["Size", "sizeName", "sizeId"], ["Color", "colorName", "colorId"],
  ["Fabric", "fabricName", "fabricId"], ["Weave", "weaveName", "weaveId"], ["Occasion", "occasionName", "occasionId"],
  ["ProductMood", "moodName", "moodId"], ["UserRole", "roleName", "roleId"],
]) {
  schemas[`New${type}`] = z.object({ [field]: catalogNameSchema });
  schemas[`${type}Mutation`] = z.object({ [record]: id, [field]: catalogNameSchema.optional() });
}

export const ADMIN_VALIDATED_INPUT_TYPES = Object.keys(schemas);

/** Validate browser form variables before any request leaves the admin client.
 * Read/search types are deliberately absent: filters can contain partial values. */
export function validateAdminFormVariables(query: string, variables: Record<string, unknown>): void {
  for (const match of query.matchAll(/\$(\w+)\s*:\s*(\w+)/g)) {
    const [, variable, type] = match;
    const schema = schemas[type];
    if (!schema) continue;
    const parsed = schema.safeParse(variables[variable]);
    if (!parsed.success) {
      const issue = parsed.error.issues[0];
      const field = issue.path.join(".").replace(/([a-z])([A-Z])/g, "$1 $2");
      throw new Error(`${field ? `${field}: ` : ""}${issue.message}`);
    }
  }
}
