"use client";

import Link from "next/link";
import { ArrowLeft, MapPin, Plus } from "lucide-react";
import { Dialog, DialogClose, DialogContent } from "@/components/ui/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { RouteFailureBanner } from "@/components/route-failure-banner";
import type { RouteFailureUi } from "@/lib/route-state";
import { cn } from "@/lib/utils";
import { Country, State, City } from "country-state-city";
import type { ReactNode } from "react";

export type ShippingAddressRow = {
  shippingAddressId: string;
  userId?: string | null;
  isDefault?: boolean;
  recipientName?: string | null;
  road?: string | null;
  apartmentNoOrName?: string | null;
  city: string;
  stateRegion: string;
  postalCode: string;
  country: string;
};

export type NewAddressState = {
  recipientName: string;
  countryIso: string;
  stateIso: string;
  city: string;
  postalCode: string;
  road: string;
  apartmentNoOrName: string;
};

type CountryOption = ReturnType<typeof Country.getAllCountries>[number];
type StateOption = ReturnType<typeof State.getStatesOfCountry>[number];
type CityOption = ReturnType<typeof City.getCitiesOfState>[number];

function GoldDivider() {
  return (
    <div className="flex items-center gap-3">
      <div className="h-px flex-1 bg-gradient-to-r from-transparent via-[var(--color-gold)]/65 to-transparent" />
      <div className="h-1.5 w-1.5 rounded-full bg-[var(--color-gold)]" />
      <div className="h-px flex-1 bg-gradient-to-r from-transparent via-[var(--color-gold)]/65 to-transparent" />
    </div>
  );
}

export function CheckoutShell({ children, className = "" }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn("storefront-page bg-[linear-gradient(135deg,#EFE9DE_0%,#F7F3EB_45%,#EEE6D8_100%)] text-[var(--foreground)]", className)}>
      <main className="storefront-page-content mx-auto w-full max-w-7xl px-4 lg:px-6">
        <div className="rounded-[36px] border border-white/70 bg-[linear-gradient(180deg,rgba(255,255,255,0.82),rgba(255,255,255,0.72))] p-4 shadow-[0_30px_90px_rgba(24,74,57,0.10)] backdrop-blur-xl lg:p-8">
          {children}
        </div>
      </main>
    </div>
  );
}

export function CheckoutUnauthenticatedView({ onSignIn }: { onSignIn: () => void }) {
  return (
    <div className="mx-auto max-w-xl py-4">
      <Link href="/bag" className="inline-flex items-center gap-2 text-sm font-medium text-[var(--color-green)] transition hover:opacity-80">
        <ArrowLeft className="h-4 w-4" />
        Back to bag
      </Link>
      <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-b border-[var(--color-green)]/8 pb-6">
        <p className="inline-flex items-center rounded-full border border-[var(--color-gold)]/30 bg-[#FFF9EF] px-3 py-2 text-[10px] font-semibold uppercase tracking-[0.22em] text-[var(--color-gold-dark)] lg:px-4 lg:text-[11px]">
          Checkout
        </p>
      </div>
      <div className="my-6">
        <GoldDivider />
      </div>
      <h1 className="font-display text-[clamp(1.875rem,calc(1.76rem_+_0.511vw),2.25rem)] leading-tight text-[var(--color-green)]">Sign in to continue</h1>
      <p className="mt-3 text-sm leading-relaxed text-[#615A50]">
        Sign in with Google or phone OTP, then you&apos;ll choose a delivery address for this order.
      </p>
      <button type="button" onClick={onSignIn} className="mt-8 inline-flex h-14 w-full max-w-sm items-center justify-center rounded-full bg-[var(--color-green)] px-6 text-[11px] font-semibold uppercase tracking-[0.24em] text-[#F6F3EA] shadow-[0_18px_32px_rgba(24,74,57,0.18)] transition hover:-translate-y-0.5 hover:bg-[var(--color-green-2)]">
        Sign in
      </button>
    </div>
  );
}

function AddAddressDialog({
  open,
  onOpenChange,
  saveAddressError,
  newAddr,
  setNewAddr,
  countryOptions,
  stateOptions,
  cityOptions,
  newAddrValid,
  savingAddress,
  onSave,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  saveAddressError: string | null;
  newAddr: NewAddressState;
  setNewAddr: (updater: (prev: NewAddressState) => NewAddressState) => void;
  countryOptions: CountryOption[];
  stateOptions: StateOption[];
  cityOptions: CityOption[];
  newAddrValid: boolean;
  savingAddress: boolean;
  onSave: () => void;
}) {
  const errorId = saveAddressError ? "checkout-address-form-error" : undefined;
  const pincodeHintId = "checkout-address-pincode-hint";
  const pincodeDescribedBy = errorId
    ? `${pincodeHintId} ${errorId}`
    : pincodeHintId;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title="New address" titleClassName="text-[11px] uppercase tracking-[0.22em] text-[#8B816D]" className="max-w-lg rounded-[22px] border border-[var(--color-green)]/10" contentClassName="max-h-[min(85vh,640px)] overflow-y-auto p-4 lg:p-5">
        <div className="grid gap-3 lg:grid-cols-2">
          <div className="lg:col-span-2">
            <label htmlFor="checkout-address-recipient" className="mb-1 block text-xs font-medium text-[#615A50]">Recipient name</label>
            <input id="checkout-address-recipient" value={newAddr.recipientName} onChange={(e) => setNewAddr((p) => ({ ...p, recipientName: e.target.value }))} autoComplete="name" className="h-11 w-full rounded-xl border border-[var(--color-line)] bg-white px-3 text-sm outline-none focus:border-[var(--color-accent-gold)]" aria-invalid={Boolean(saveAddressError)} aria-describedby={errorId} />
          </div>
          <div className="lg:col-span-2">
            <label htmlFor="checkout-address-line2" className="mb-1 block text-xs font-medium text-[#615A50]">Apartment, building, or house name (optional)</label>
            <input id="checkout-address-line2" value={newAddr.apartmentNoOrName} onChange={(e) => setNewAddr((p) => ({ ...p, apartmentNoOrName: e.target.value }))} autoComplete="address-line2" className="h-11 w-full rounded-xl border border-[var(--color-line)] bg-white px-3 text-sm outline-none focus:border-[var(--color-accent-gold)]" />
          </div>
          <div className="lg:col-span-2">
            <label htmlFor="checkout-address-line1" className="mb-1 block text-xs font-medium text-[#615A50]">Street / road</label>
            <input id="checkout-address-line1" value={newAddr.road} onChange={(e) => setNewAddr((p) => ({ ...p, road: e.target.value }))} className="h-11 w-full rounded-xl border border-[var(--color-line)] bg-white px-3 text-sm outline-none focus:border-[var(--color-accent-gold)]" aria-invalid={Boolean(saveAddressError)} aria-describedby={errorId} />
          </div>
          <div className="lg:col-span-2">
            <label htmlFor="checkout-address-country" className="mb-1 block text-xs font-medium text-[#615A50]">Country</label>
            <Select value={newAddr.countryIso} onValueChange={(countryIso) => setNewAddr((p) => ({ ...p, countryIso, stateIso: "", city: "" }))}>
              <SelectTrigger id="checkout-address-country" aria-label="Country" aria-describedby={errorId} aria-invalid={Boolean(saveAddressError)}><SelectValue placeholder="Country" /></SelectTrigger>
              <SelectContent>{countryOptions.map((c) => <SelectItem key={c.isoCode} value={c.isoCode}>{c.name}</SelectItem>)}</SelectContent>
            </Select>
          </div>
          <div>
            <label htmlFor="checkout-address-state" className="mb-1 block text-xs font-medium text-[#615A50]">State / region</label>
            <Select value={newAddr.stateIso || undefined} onValueChange={(stateIso) => setNewAddr((p) => ({ ...p, stateIso, city: "" }))} disabled={!newAddr.countryIso || stateOptions.length === 0}>
              <SelectTrigger id="checkout-address-state" aria-label="State or region" aria-describedby={errorId} aria-invalid={Boolean(saveAddressError)}><SelectValue placeholder="State / region" /></SelectTrigger>
              <SelectContent>{stateOptions.map((s) => <SelectItem key={s.isoCode} value={s.isoCode}>{s.name}</SelectItem>)}</SelectContent>
            </Select>
          </div>
          <div>
            <label htmlFor="checkout-address-city" className="mb-1 block text-xs font-medium text-[#615A50]">City</label>
            {cityOptions.length > 0 ? (
              <Select value={newAddr.city || undefined} onValueChange={(city) => setNewAddr((p) => ({ ...p, city }))} disabled={!newAddr.stateIso}>
                <SelectTrigger id="checkout-address-city" aria-label="City" aria-describedby={errorId} aria-invalid={Boolean(saveAddressError)}><SelectValue placeholder="City" /></SelectTrigger>
                <SelectContent>{cityOptions.map((c) => <SelectItem key={c.name} value={c.name}>{c.name}</SelectItem>)}</SelectContent>
              </Select>
            ) : (
              <input id="checkout-address-city" value={newAddr.city} onChange={(e) => setNewAddr((p) => ({ ...p, city: e.target.value }))} disabled={!newAddr.stateIso} className="h-11 w-full rounded-xl border border-[var(--color-line)] bg-white px-3 text-sm outline-none focus:border-[var(--color-accent-gold)] disabled:opacity-50" aria-invalid={Boolean(saveAddressError)} aria-describedby={errorId} />
            )}
          </div>
          <div>
            <label htmlFor="checkout-address-postal" className="mb-1 block text-xs font-medium text-[#615A50]">Pincode (6 digits)</label>
            <p id={pincodeHintId} className="sr-only">Enter a 6-digit postal code.</p>
            <input id="checkout-address-postal" value={newAddr.postalCode} onChange={(e) => setNewAddr((p) => ({ ...p, postalCode: e.target.value.replace(/\D/g, "").slice(0, 6) }))} inputMode="numeric" className="h-11 w-full rounded-xl border border-[var(--color-line)] bg-white px-3 text-sm outline-none focus:border-[var(--color-accent-gold)]" aria-invalid={Boolean(saveAddressError)} aria-describedby={pincodeDescribedBy} />
          </div>
        </div>
        {saveAddressError && <p data-error="true" id="checkout-address-form-error" role="alert" className="mt-3 text-sm text-[var(--color-error)]">{saveAddressError}</p>}
        <div className="mt-5 flex flex-wrap items-center gap-3">
          <button type="button" disabled={!newAddrValid || savingAddress} onClick={onSave} className="rounded-full bg-[var(--color-green)] px-6 py-2.5 text-xs font-semibold uppercase tracking-[0.16em] text-[#F6F3EA] transition-opacity hover:opacity-90 disabled:opacity-50">
            {savingAddress ? "Saving..." : "Save address"}
          </button>
          <DialogClose asChild>
            <button type="button" className="text-xs font-semibold uppercase tracking-[0.14em] text-[#615A50] transition hover:text-[var(--color-green)]">Cancel</button>
          </DialogClose>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function formatAddressLine(a: ShippingAddressRow): string {
  const tail = [a.recipientName, [a.apartmentNoOrName, a.road].filter(Boolean).join(", "), a.city, a.stateRegion, a.postalCode, a.country].filter((p) => p && String(p).trim());
  return tail.join(" | ") || "Saved address";
}

export function CheckoutAuthenticatedView({
  loadingList,
  loadFailure,
  onRetryLoadAddresses,
  onSignInAgain,
  addresses,
  selectedId,
  setSelectedId,
  showAddForm,
  setShowAddForm,
  saveAddressError,
  setSaveAddressError,
  newAddr,
  setNewAddr,
  countryOptions,
  stateOptions,
  cityOptions,
  newAddrValid,
  savingAddress,
  onSaveAddress,
  paymentLoading,
  paymentMessage,
  onPay,
}: {
  loadingList: boolean;
  loadFailure: RouteFailureUi | null;
  onRetryLoadAddresses: () => void;
  onSignInAgain: () => void;
  addresses: ShippingAddressRow[];
  selectedId: string | null;
  setSelectedId: (id: string) => void;
  showAddForm: boolean;
  setShowAddForm: (open: boolean) => void;
  saveAddressError: string | null;
  setSaveAddressError: (value: string | null) => void;
  newAddr: NewAddressState;
  setNewAddr: (updater: (prev: NewAddressState) => NewAddressState) => void;
  countryOptions: CountryOption[];
  stateOptions: StateOption[];
  cityOptions: CityOption[];
  newAddrValid: boolean;
  savingAddress: boolean;
  onSaveAddress: () => void;
  paymentLoading: boolean;
  paymentMessage: string | null;
  onPay: () => void;
}) {
  return (
    <div className="mx-auto max-w-3xl">
      <Link href="/bag" className="inline-flex items-center gap-2 text-sm font-medium text-[var(--color-green)] transition hover:opacity-80">
        <ArrowLeft className="h-4 w-4" />Back to bag
      </Link>
      <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-b border-[var(--color-green)]/8 pb-6">
        <p className="inline-flex items-center rounded-full border border-[var(--color-gold)]/30 bg-[#FFF9EF] px-3 py-2 text-[10px] font-semibold uppercase tracking-[0.22em] text-[var(--color-gold-dark)] lg:px-4 lg:text-[11px]">Checkout</p>
        <p className="text-[10px] font-semibold uppercase tracking-[0.24em] text-[#8B816D]">Step 1 · Delivery</p>
      </div>
      <div className="my-6"><GoldDivider /></div>
      <h1 className="font-display text-[clamp(1.875rem,calc(1.76rem_+_0.511vw),2.25rem)] leading-tight text-[var(--color-green)]">Delivery address</h1>
      <p className="mt-2 text-sm text-[#615A50]">Choose where we should ship this order. Manage addresses anytime from your profile.</p>
      {loadingList && <p className="mt-10 text-sm text-[#615A50]">Loading your addresses...</p>}
      {loadFailure && (
        <RouteFailureBanner
          failure={loadFailure}
          onRetry={loadFailure.kind === "retryable" ? onRetryLoadAddresses : undefined}
          onSignIn={
            loadFailure.kind === "unauthorized" || loadFailure.kind === "stale"
              ? onSignInAgain
              : undefined
          }
          className="mt-6"
        />
      )}
      {!loadingList && !loadFailure && (
        <section className="mt-10">
          <h2 className="text-[11px] font-semibold uppercase tracking-[0.24em] text-[#8B816D]">Saved addresses</h2>
          {addresses.length === 0 ? <p className="mt-4 rounded-[22px] border border-dashed border-[var(--color-green)]/15 bg-[#FFFDF8]/80 px-4 py-8 text-center text-sm text-[#615A50]">You don&apos;t have any saved addresses yet.</p> : (
            <ul className="mt-4 space-y-3">
              {addresses.map((a) => {
                const sel = selectedId === a.shippingAddressId;
                return (
                  <li key={a.shippingAddressId}>
                    <button type="button" onClick={() => setSelectedId(a.shippingAddressId)} className={cn("flex w-full items-start gap-4 rounded-[22px] border p-4 text-left transition", sel ? "border-[var(--color-green)] bg-[var(--color-green)]/[0.06] shadow-[0_2px_8px_rgba(24,74,57,0.08)]" : "border-[var(--color-green)]/10 bg-[linear-gradient(180deg,#FFFDF9_0%,#FAF6EF_100%)] hover:border-[var(--color-green)]/20")}>
                      <span className={cn("mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border-2", sel ? "border-[var(--color-green)] bg-[var(--color-green)]" : "border-[var(--color-green)]/25 bg-white")}>{sel && <span className="h-2 w-2 rounded-full bg-white" />}</span>
                      <span className="min-w-0 flex-1"><span className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.2em] text-[#8B816D]"><MapPin className="h-3.5 w-3.5" />Deliver to</span><span className="mt-1 block break-words text-sm leading-relaxed text-[var(--color-green)]">{formatAddressLine(a)}</span></span>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          <div className="mt-6">
            <button type="button" onClick={() => { setShowAddForm(true); setSaveAddressError(null); }} className="inline-flex w-full items-center justify-center gap-2 rounded-[22px] border border-dashed border-[var(--color-green)]/20 bg-white/60 py-4 text-sm font-semibold text-[var(--color-green)] transition hover:border-[var(--color-gold)]/50 hover:bg-[#FFF9EF]/90 lg:w-auto lg:px-8">
              <Plus className="h-4 w-4" strokeWidth={2} />Add new address
            </button>
          </div>
          <AddAddressDialog open={showAddForm} onOpenChange={(open) => { if (!open) { setShowAddForm(false); setSaveAddressError(null); } }} saveAddressError={saveAddressError} newAddr={newAddr} setNewAddr={setNewAddr} countryOptions={countryOptions} stateOptions={stateOptions} cityOptions={cityOptions} newAddrValid={newAddrValid} savingAddress={savingAddress} onSave={onSaveAddress} />
        </section>
      )}
      {addresses.length > 0 && (
        <div className="mt-10 border-t border-[var(--color-green)]/8 pt-8">
          <button type="button" disabled={!selectedId || paymentLoading} onClick={onPay} className="inline-flex h-14 w-full max-w-md items-center justify-center rounded-full bg-[var(--color-gold)] px-6 text-[11px] font-semibold uppercase tracking-[0.24em] text-[var(--color-deep)] shadow-[0_16px_28px_rgba(var(--color-gold-rgb),0.28)] transition hover:-translate-y-0.5 hover:bg-[var(--color-gold-soft)] disabled:opacity-50">
            {paymentLoading ? "Opening payment..." : "Continue to payment"}
          </button>
          {paymentMessage && <p className="mt-4 text-center text-xs text-[#615A50]" role="status" aria-live="polite">{paymentMessage}</p>}
        </div>
      )}
    </div>
  );
}
