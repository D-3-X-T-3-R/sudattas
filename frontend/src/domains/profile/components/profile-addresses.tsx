import { useState, type Dispatch, type SetStateAction } from "react";
import { AddressBlock } from "@/components/address-block";
import { AddressForm, EMPTY_ADDRESS } from "@/components/address-form";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { RowsSkeleton } from "@/components/ui/skeleton";
import { ProfileSection } from "@/domains/profile/components/profile-section";
import { TextAction } from "@/domains/profile/components/text-action";
import type { ShippingAddressRow } from "@/domains/profile/order-types";
import type { AddressFormState } from "@/domains/profile/types";

type ProfileAddressesProps = {
  loading: boolean;
  addresses: ShippingAddressRow[];
  form: AddressFormState;
  setForm: Dispatch<SetStateAction<AddressFormState>>;
  error: string | null;
  clearError: () => void;
  saving: boolean;
  addAddress: () => Promise<boolean | undefined>;
  updateAddress: (shippingAddressId: string) => Promise<boolean | undefined>;
  deleteAddress: (shippingAddressId: string) => Promise<void>;
  setDefaultAddress: (shippingAddressId: string) => Promise<void>;
};

export function ProfileAddresses({
  loading,
  addresses,
  form,
  setForm,
  error,
  clearError,
  saving,
  addAddress,
  updateAddress,
  deleteAddress,
  setDefaultAddress,
}: ProfileAddressesProps) {
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [removing, setRemoving] = useState<ShippingAddressRow | null>(null);

  const openForm = (address?: ShippingAddressRow) => {
    clearError();
    setEditingId(address?.shippingAddressId ?? null);
    setForm(address ? {
      recipientName: address.recipientName ?? "",
      phoneNumber: address.phoneNumber ?? "",
      country: address.country ?? "",
      stateRegion: address.stateRegion ?? "",
      city: address.city ?? "",
      postalCode: address.postalCode ?? "",
      road: address.road ?? "",
      apartmentNoOrName: address.apartmentNoOrName ?? "",
    } : EMPTY_ADDRESS);
    setDialogOpen(true);
  };

  const save = async () => {
    const saved = await (editingId ? updateAddress(editingId) : addAddress());
    if (!saved) return;
    setEditingId(null);
    setDialogOpen(false);
  };

  const confirmRemove = () => {
    if (!removing) return;
    setRemoving(null);
    void deleteAddress(removing.shippingAddressId);
  };

  return (
    <ProfileSection
      title="Addresses"
      action={<Button className="profile-add-address" type="button" onClick={() => openForm()}>Add address</Button>}
    >
      {loading ? (
        <RowsSkeleton label="Loading addresses" rows={3} />
      ) : addresses.length === 0 ? (
        <p className="text-sm text-[var(--color-muted)]">No addresses yet. Add one to check out faster.</p>
      ) : (
        <Card className="p-0">
          <ul className="divide-y divide-[var(--color-line)]">
            {addresses.map((address) => (
              <li key={address.shippingAddressId} className="p-4 pb-1.5 text-sm lg:px-6">
                <div className="flex items-start justify-between gap-3">
                  <AddressBlock address={address} className="min-w-0" />
                  {address.isDefault ? <p className="shrink-0 font-semibold leading-relaxed text-[var(--color-gold-text)]">Default</p> : null}
                </div>
                <div className="flex flex-wrap gap-x-5">
                  <TextAction onClick={() => openForm(address)}>Edit</TextAction>
                  {address.isDefault ? null : (
                    <TextAction onClick={() => void setDefaultAddress(address.shippingAddressId)}>Make default</TextAction>
                  )}
                  <TextAction destructive onClick={() => setRemoving(address)}>Remove</TextAction>
                </div>
              </li>
            ))}
          </ul>
        </Card>
      )}

      <Dialog open={dialogOpen} onOpenChange={setDialogOpen}>
        <DialogContent title={editingId ? "Edit address" : "Add address"} className="max-w-xl">
          <AddressForm
            key={editingId ?? "new"}
            idPrefix="profile"
            value={form}
            onChange={setForm}
            error={error}
            saving={saving}
            submitLabel={editingId ? "Update address" : "Save address"}
            onCancel={() => setDialogOpen(false)}
            onSubmit={() => void save()}
          />
        </DialogContent>
      </Dialog>

      <Dialog open={!!removing} onOpenChange={(open) => { if (!open) setRemoving(null); }}>
        <DialogContent title="Remove this address?" className="max-w-md">
          {removing ? <AddressBlock address={removing} /> : null}
          <div className="mt-5 flex flex-wrap gap-2">
            <Button type="button" onClick={() => setRemoving(null)}>Keep it</Button>
            <Button type="button" variant="outline" data-destructive={true} onClick={confirmRemove}>Yes, remove address</Button>
          </div>
        </DialogContent>
      </Dialog>
    </ProfileSection>
  );
}
