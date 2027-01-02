"use client";

import { Input, type InputProps } from "@/components/ui/input";
import { requiredPhoneSchema } from "@/lib/validation-schemas";

export function PhoneNumberInput({ value, id, required = true, ...props }: InputProps) {
  const invalid = Boolean(value) && !requiredPhoneSchema.safeParse(String(value)).success;
  const hintId = `${id}-validation`;
  return <>
    <Input {...props} id={id} value={value} type="tel" inputMode="tel" autoComplete="tel" required={required} maxLength={20}
      aria-invalid={invalid || props["aria-invalid"]}
      aria-describedby={[props["aria-describedby"], invalid ? hintId : null].filter(Boolean).join(" ") || undefined} />
    {invalid && <p id={hintId} role="status" className="mt-1 text-xs text-[var(--color-error)]">Enter a valid phone number with 10 to 15 digits.</p>}
  </>;
}
