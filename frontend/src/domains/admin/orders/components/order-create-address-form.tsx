"use client";

import { PhoneNumberInput } from "@/components/phone-number-input";
import { AddressLocationFields } from "@/components/address-location-fields";
import { addressInputSchema } from "@/lib/validation-schemas";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export interface AddressDraft {
  country: string;
  stateRegion: string;
  city: string;
  postalCode: string;
  road: string;
  apartmentNoOrName: string;
  recipientName: string;
  phoneNumber: string;
}

export const EMPTY_ADDRESS_DRAFT: AddressDraft = {
  country: "India",
  stateRegion: "",
  city: "",
  postalCode: "",
  road: "",
  apartmentNoOrName: "",
  recipientName: "",
  phoneNumber: "",
};

interface OrderCreateAddressFormProps {
  draft: AddressDraft;
  setDraft: (updater: (draft: AddressDraft) => AddressDraft) => void;
  isPending: boolean;
  error: string;
  onSave: () => void;
}

/** New-address form used inline by OrderCreateCustomerCard when the selected customer has no
 * saved address to reuse. Split out purely to keep that component under the line-count limit. */
export function OrderCreateAddressForm({
  draft,
  setDraft,
  isPending,
  error,
  onSave,
}: OrderCreateAddressFormProps) {
  return (
    <div className="mt-3 grid grid-cols-1 gap-2.5 rounded-lg border border-[var(--color-line)] p-3 sm:grid-cols-2">
      <Input
        value={draft.recipientName}
        onChange={(e) => setDraft((d) => ({ ...d, recipientName: e.target.value }))}
        placeholder="Recipient name"
        className="rounded-lg text-[15px]"
      />
      <PhoneNumberInput
        id="admin-order-address-phone"
        value={draft.phoneNumber}
        onChange={(e) => setDraft((d) => ({ ...d, phoneNumber: e.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20) }))}
        placeholder="Phone number"
        className="rounded-lg text-[15px]"
      />
      <Input
        value={draft.road}
        onChange={(e) => setDraft((d) => ({ ...d, road: e.target.value }))}
        placeholder="Road / street"
        className="rounded-lg text-[15px] sm:col-span-2"
      />
      <Input
        value={draft.apartmentNoOrName}
        onChange={(e) => setDraft((d) => ({ ...d, apartmentNoOrName: e.target.value }))}
        placeholder="Apartment / building"
        className="rounded-lg text-[15px] sm:col-span-2"
      />
      <AddressLocationFields value={draft} onChange={setDraft} idPrefix="admin-order-address" />
      <Button
        type="button"
        size="sm"
        disabled={isPending || !addressInputSchema.safeParse(draft).success}
        onClick={onSave}
        className="sm:col-span-2"
      >
        {isPending ? "Saving…" : "Save address"}
      </Button>
      {error && (
        <p data-error="true" className="text-sm text-[var(--color-error)] sm:col-span-2" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
