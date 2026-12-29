"use client";

import { useState, type Dispatch, type FormEvent, type SetStateAction } from "react";
import { AddressLocationFields } from "@/components/address-location-fields";
import { PhoneNumberInput } from "@/components/phone-number-input";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { addressInputSchema } from "@/lib/validation-schemas";
import type { AddressFormState } from "@/domains/profile/types";

export const EMPTY_ADDRESS: AddressFormState = {
  recipientName: "",
  phoneNumber: "",
  country: "India",
  stateRegion: "",
  city: "",
  postalCode: "",
  road: "",
  apartmentNoOrName: "",
};

export function parseAddressForm(value: AddressFormState) {
  return addressInputSchema.safeParse({
    recipientName: value.recipientName.trim() || null,
    phoneNumber: value.phoneNumber.trim() || null,
    country: value.country.trim(),
    stateRegion: value.stateRegion.trim(),
    city: value.city.trim(),
    postalCode: value.postalCode.replace(/\D/g, "").slice(0, 6),
    road: value.road.trim(),
    apartmentNoOrName: value.apartmentNoOrName.trim() || null,
  });
}

const labelClass = "mb-1 block text-xs text-[var(--color-muted)]";

/** The one address form used by the bag and the profile. */
export function AddressForm({ value, onChange, idPrefix, error, saving, submitLabel = "Save address", onSubmit, onCancel }: {
  value: AddressFormState;
  onChange: Dispatch<SetStateAction<AddressFormState>>;
  idPrefix: string;
  /** Message from the server; field problems are handled here. */
  error?: string | null;
  saving: boolean;
  submitLabel?: string;
  onSubmit: () => void;
  onCancel: () => void;
}) {
  const [submitted, setSubmitted] = useState(false);
  const errorId = `${idPrefix}-form-error`;
  const parsed = parseAddressForm(value);
  const issues = submitted && !parsed.success ? parsed.error.issues : [];
  // Inputs and location fields show their own message; anything else appears above the buttons.
  const [fieldsShowProblem, setFieldsShowProblem] = useState(false);
  const message = issues.length ? (fieldsShowProblem ? null : issues[0].message) : error;
  const set = (field: keyof AddressFormState, next: string) => onChange((previous) => ({ ...previous, [field]: next }));
  // Only the field with the problem is marked.
  const invalid = (field: keyof AddressFormState) => {
    const wrong = issues.some((issue) => issue.path[0] === field);
    return { "aria-invalid": wrong, "aria-describedby": wrong && message ? errorId : undefined };
  };

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving) return;
    // checkValidity shows each field's inline message without the browser's pop-up covering it.
    const fieldsValid = event.currentTarget.checkValidity();
    if (parsed.success && fieldsValid) {
      setSubmitted(false);
      onSubmit();
      return;
    }
    setSubmitted(true);
    const wrongFields = parsed.success ? [] : parsed.error.issues.map((issue) => issue.path[0]);
    setFieldsShowProblem(!fieldsValid || wrongFields.includes("phoneNumber"));
    [...event.currentTarget.querySelectorAll<HTMLInputElement | HTMLSelectElement>("input, select")]
      .find((field) => !field.validity.valid || wrongFields.includes(field.name as keyof AddressFormState))
      ?.focus();
  }

  return (
    <form noValidate onSubmit={handleSubmit}>
      <div className="grid gap-4 lg:grid-cols-2">
        <div>
          <label htmlFor={`${idPrefix}-recipient-name`} className={labelClass}>Recipient name</label>
          <Input
            id={`${idPrefix}-recipient-name`}
            name="recipientName"
            required
            maxLength={255}
            autoComplete="name"
            value={value.recipientName}
            onChange={(event) => set("recipientName", event.target.value)}
            {...invalid("recipientName")}
          />
        </div>
        <div>
          <label htmlFor={`${idPrefix}-phone-number`} className={labelClass}>Phone number</label>
          <PhoneNumberInput
            id={`${idPrefix}-phone-number`}
            name="phoneNumber"
            value={value.phoneNumber}
            onChange={(event) => set("phoneNumber", event.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20))}
            {...invalid("phoneNumber")}
          />
        </div>
        <div>
          <label htmlFor={`${idPrefix}-road`} className={labelClass}>Road / street</label>
          <Input
            id={`${idPrefix}-road`}
            name="road"
            required
            maxLength={500}
            autoComplete="address-line1"
            value={value.road}
            onChange={(event) => set("road", event.target.value)}
            {...invalid("road")}
          />
        </div>
        <div>
          <label htmlFor={`${idPrefix}-apartment`} className={labelClass}>Apartment / house (optional)</label>
          <Input
            id={`${idPrefix}-apartment`}
            name="apartmentNoOrName"
            maxLength={500}
            autoComplete="address-line2"
            value={value.apartmentNoOrName}
            onChange={(event) => set("apartmentNoOrName", event.target.value)}
            {...invalid("apartmentNoOrName")}
          />
        </div>
        <AddressLocationFields value={value} onChange={onChange} idPrefix={idPrefix} showErrors={submitted} />
      </div>
      {message ? (
        <p data-error="true" id={errorId} role="alert" className="mt-4 text-sm text-[var(--color-error)]">{message}</p>
      ) : null}
      <div className="mt-6 flex flex-wrap gap-2">
        <Button type="submit" disabled={saving}>{saving ? "Saving..." : submitLabel}</Button>
        <Button type="button" variant="outline" onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}
