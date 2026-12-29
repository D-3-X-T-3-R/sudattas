import { z } from "zod";

const baseSchema = z.object({
  cancelWindowHours: z.number().int().min(1).max(8760),
  // Default covers a backend or saved settings from before this field existed.
  unpaidOrderHoldMinutes: z.number().int().min(5).max(1440).default(30),
  returnWindowDays: z.number().int().min(1).max(365),
  pickupDelayHours: z.number().int().min(1).max(8760),
  freeShippingThresholdMinor: z.number().int().min(0).max(2147483647),
  pickupLocation: z.string().trim().min(1).max(100),
  pickupPostcode: z.string().regex(/^(\d{6})?$/),
  defaultWeightKg: z.number().min(0.05).max(1000),
  packageLengthCm: z.number().min(0.1).max(200),
  packageBreadthCm: z.number().min(0.1).max(200),
  packageHeightCm: z.number().min(0.1).max(200),
  courierId: z.number().int().positive().nullable(),
  notificationEmails: z.array(z.email()).max(20),
  storeDisplayName: z.string().trim().min(1).max(160),
}).strict();
export const businessSettingsSchema = baseSchema.refine((value) => value.pickupDelayHours >= value.cancelWindowHours, {
  message: "Pickup delay must be at least the cancellation window.", path: ["pickupDelayHours"],
});

export type BusinessSettings = z.infer<typeof businessSettingsSchema>;
export const storefrontSettingsSchema = baseSchema.pick({
  cancelWindowHours: true, returnWindowDays: true, pickupDelayHours: true,
  freeShippingThresholdMinor: true, storeDisplayName: true,
});
export type StorefrontSettings = z.infer<typeof storefrontSettingsSchema>;
export const STOREFRONT_SETTINGS_FIELDS = "cancelWindowHours returnWindowDays pickupDelayHours freeShippingThresholdMinor storeDisplayName";
