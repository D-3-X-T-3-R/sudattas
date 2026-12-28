import { z } from "zod";
import {
  MAX_MONEY_PAISE,
  RUPEES_INPUT_REGEX,
  rupeesInputToPaise,
} from "@/lib/money";

/**
 * Mirror of backend/graphql/src/validation.rs constants.
 * Keep these in sync with scripts/check-validation-parity.sh.
 */
export const BACKEND_MAX_SKU_SLUG_LEN = 128;
export const BACKEND_MAX_QUANTITY_PER_ITEM = 999;
export const BACKEND_MAX_ADDRESS_LINE_LEN = 500;
export const BACKEND_POSTAL_CODE_LEN = 6;
export const BACKEND_MAX_META_TITLE_LEN = 70;
export const BACKEND_MAX_META_DESCRIPTION_LEN = 160;

export const costPriceInputSchema = z.string().trim()
  .min(1, "Cost price is required")
  .regex(RUPEES_INPUT_REGEX, "Enter a valid cost price (up to 2 decimals)")
  .refine(value => rupeesInputToPaise(value) <= MAX_MONEY_PAISE, "Cost price exceeds supported maximum");

export const PINCODE_REGEX = new RegExp(`^\\d{${BACKEND_POSTAL_CODE_LEN}}$`);
export const PHONE_ALLOWED_REGEX = /^[0-9+\-()\s]+$/;

export const phoneSchema = z
  .string()
  .trim()
  .refine(
    (v) => v.length === 0 || (PHONE_ALLOWED_REGEX.test(v) && v.replace(/\D/g, "").length >= 10 && v.replace(/\D/g, "").length <= 15),
    "Phone must contain 10 to 15 digits and only valid phone characters"
  );

export const requiredPhoneSchema = z
  .string()
  .trim()
  .min(1, "Mobile number is required")
  .refine(
    (v) => PHONE_ALLOWED_REGEX.test(v) && v.replace(/\D/g, "").length >= 10 && v.replace(/\D/g, "").length <= 15,
    "Phone must contain 10 to 15 digits and only valid phone characters"
  );

export const genderSchema = z.enum(["male", "female", "other"]);

export const dateOfBirthSchema = z
  .string()
  .trim()
  .regex(/^\d{4}-\d{2}-\d{2}$/, "Date of birth must be a valid date")
  .refine((v) => {
    const parsed = new Date(v);
    return !Number.isNaN(parsed.getTime()) && parsed.toISOString().slice(0, 10) === v && parsed.getTime() <= Date.now();
  }, "Enter a valid date of birth that is not in the future");

export const profileUpdateSchema = z.object({
  firstName: z.string().trim().min(1, "First name is required").max(255, "First name must be at most 255 characters"),
  lastName: z.string().trim().max(255, "Last name must be at most 255 characters").optional(),
  gender: genderSchema.optional(),
  dateOfBirth: dateOfBirthSchema.optional(),
  phoneNumber: requiredPhoneSchema,
});

export const addressInputSchema = z.object({
  country: z.string().trim().min(2, "Country is required").max(128),
  stateRegion: z.string().trim().min(2, "State/region is required").max(128),
  city: z.string().trim().min(2, "City is required").max(128),
  postalCode: z
    .string()
    .trim()
    .regex(PINCODE_REGEX, `Pincode must be exactly ${BACKEND_POSTAL_CODE_LEN} digits`),
  road: z
    .string()
    .trim()
    .min(1, "Road/street is required")
    .max(
      BACKEND_MAX_ADDRESS_LINE_LEN,
      `Road/street must be at most ${BACKEND_MAX_ADDRESS_LINE_LEN} characters`
    ),
  // Apartment/house is the one genuinely optional line — everything else on an address is
  // required to actually get a courier to the right door.
  apartmentNoOrName: z.string().trim().max(BACKEND_MAX_ADDRESS_LINE_LEN, "Apartment / house must be at most 500 characters").nullable().optional(),
  recipientName: z
    .string()
    .trim()
    .min(1, "Recipient name is required")
    .max(255, "Recipient name must be at most 255 characters"),
  phoneNumber: requiredPhoneSchema,
});

// Accept positive rupee amount with up to 2 decimal places.
export const rupeesInputSchema = z
  .string()
  .trim()
  .regex(RUPEES_INPUT_REGEX, "Enter a valid amount (up to 2 decimals)")
  .refine((v) => rupeesInputToPaise(v) > 0, "Amount must be greater than 0")
  .refine(
    (v) => rupeesInputToPaise(v) <= MAX_MONEY_PAISE,
    "Amount exceeds supported maximum"
  );
