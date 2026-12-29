import type { Ref } from "react";
import { RowsSkeleton } from "@/components/ui/skeleton";
import { SlidingTabIndicator } from "@/components/ui/sliding-tab-indicator";
import { cn } from "@/lib/utils";

export type ShippingAddressRow = {
  shippingAddressId: string;
  recipientName?: string | null;
  phoneNumber?: string | null;
  isDefault?: boolean;
  country: string;
  stateRegion: string;
  city: string;
  postalCode: string;
  road?: string | null;
  apartmentNoOrName?: string | null;
};

export type PaymentMode = "prepaid" | "cod";

const PAYMENT_MODES: { id: PaymentMode; label: string }[] = [
  { id: "prepaid", label: "Pay online" },
  { id: "cod", label: "Cash on delivery" },
];

const joined = (parts: (string | null | undefined)[]) => parts.filter((part) => part?.trim()).join(", ");

export function AddressBlock({ address, className }: { address: ShippingAddressRow; className?: string }) {
  const street = joined([address.apartmentNoOrName, address.road]);
  const region = joined([address.city, address.stateRegion, address.postalCode]);
  return (
    <div className={cn("text-sm leading-relaxed", className)}>
      <p className="font-semibold text-[var(--color-ink)]">{address.recipientName}</p>
      {street ? <p className="text-[var(--color-ink)]">{street}</p> : null}
      {region ? <p className="text-[var(--color-muted)]">{region}</p> : null}
      {address.phoneNumber ? <p className="text-[var(--color-muted)]">{address.phoneNumber}</p> : null}
    </div>
  );
}

/** One line for the mobile checkout bar, so the address is never a surprise after tapping. */
export function checkoutNote(address: ShippingAddressRow | null, paymentMode: PaymentMode): string | null {
  if (!address) return null;
  const to = joined([address.recipientName, address.postalCode]) || address.city;
  return `To ${to} · ${PAYMENT_MODES.find((mode) => mode.id === paymentMode)?.label}`;
}

type DeliverySectionProps = {
  signedIn: boolean;
  loading: boolean;
  address: ShippingAddressRow | null;
  buttonRef: Ref<HTMLButtonElement>;
  onSignIn: () => void;
  onChange: () => void;
  onAdd: () => void;
};

export function DeliverySection({ signedIn, loading, address, buttonRef, onSignIn, onChange, onAdd }: DeliverySectionProps) {
  const action = !signedIn
    ? { label: "Sign in", run: onSignIn }
    : address ? { label: "Change", run: onChange } : { label: "Add address", run: onAdd };
  return (
    <section>
      <div className="flex items-center justify-between gap-3">
        <h2 className="text-base font-semibold text-[var(--color-ink)]">Deliver to</h2>
        {loading ? null : (
          <button
            ref={buttonRef}
            type="button"
            onClick={action.run}
            className="inline-flex min-h-11 items-center text-sm font-semibold text-[var(--color-green)] underline decoration-[var(--color-gold)] underline-offset-4 hover:text-[var(--color-green-2)]"
          >
            {action.label}
          </button>
        )}
      </div>
      {loading ? (
        <RowsSkeleton label="Loading delivery address" rows={1} />
      ) : signedIn && address ? (
        <AddressBlock address={address} className="break-words" />
      ) : (
        <p className="text-sm text-[var(--color-muted)]">
          {signedIn ? "Add an address to see delivery costs." : "Sign in to choose a delivery address."}
        </p>
      )}
    </section>
  );
}

export function PaymentSection({ value, disabled, onChange }: { value: PaymentMode; disabled: boolean; onChange: (mode: PaymentMode) => void }) {
  return (
    <section>
      <h2 id="bag-payment-heading" className="text-base font-semibold text-[var(--color-ink)]">Payment</h2>
      <div
        role="group"
        aria-labelledby="bag-payment-heading"
        className="relative mt-2 grid grid-cols-2 rounded-[var(--radius-control)] border border-[var(--color-line)] bg-[var(--color-surface-soft)]"
      >
        {PAYMENT_MODES.map((mode) => (
          <button
            key={mode.id}
            type="button"
            disabled={disabled}
            data-tab-id={mode.id}
            onClick={() => onChange(mode.id)}
            aria-pressed={value === mode.id}
            className={cn(
              "relative z-10 min-h-11 px-2 text-sm transition-colors disabled:opacity-50",
              value === mode.id ? "font-semibold text-[var(--color-green)]" : "text-[var(--color-muted)] hover:text-[var(--color-ink)]"
            )}
          >
            {mode.label}
          </button>
        ))}
        <SlidingTabIndicator
          activeId={value}
          className="rounded-[var(--radius-control)] border border-[var(--color-green)] bg-[var(--color-surface)]"
        />
      </div>
    </section>
  );
}
