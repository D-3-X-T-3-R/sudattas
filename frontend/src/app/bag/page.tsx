"use client";

import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { useReducedMotion } from "framer-motion";
import { useSession } from "next-auth/react";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { SectionHeader } from "@/components/ui/page-shell";
import { cn } from "@/lib/utils";
import { useStorefront } from "@/context/storefront-context";
import { useStorefrontLogin } from "@/context/storefront-login-context";
import { getGuestSessionId } from "@/lib/session";
import { fetchApiEnvelope } from "@/lib/api-envelope";
import { addressInputSchema } from "@/lib/validation-schemas";
import { BagEmptyState } from "@/domains/bag/components/bag-empty-state";
import { BagContent } from "@/domains/bag/components/bag-content";
import { BagMobileCheckoutBar } from "@/domains/bag/components/bag-mobile-checkout-bar";
import { OrderSummaryPanel } from "@/domains/bag/components/order-summary-panel";
import { useRazorpayCheckout } from "@/hooks/use-razorpay-checkout";
import { useCouponFlow } from "@/domains/bag/hooks/use-coupon-flow";
import { useShippingEstimate } from "@/domains/bag/hooks/use-shipping-estimate";
import { BagSkeleton } from "@/components/page-skeletons";
import { RowsSkeleton } from "@/components/ui/skeleton";

type CatalogSize = { sizeId: string; sizeName: string };

type ShippingAddressRow = {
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

type AddressFormState = {
  recipientName: string;
  phoneNumber: string;
  country: string;
  stateRegion: string;
  city: string;
  postalCode: string;
  road: string;
  apartmentNoOrName: string;
};

function AddressBlock({ address, className }: { address: ShippingAddressRow | null; className?: string }) {
  if (!address) {
    return <p className={cn("text-sm text-[var(--color-ink)]", className)}>Select a delivery address</p>;
  }
  const street = [address.apartmentNoOrName, address.road].filter((v) => v && v.trim()).join(", ");
  const region = [address.city, address.stateRegion, address.postalCode].filter((v) => v && v.trim()).join(", ");

  return (
    <div className={className}>
      <p className="text-sm font-semibold text-[var(--color-ink)]">
        {address.recipientName}
        {address.phoneNumber ? (
          <span className="ml-2 font-normal text-[var(--color-muted)]">{address.phoneNumber}</span>
        ) : null}
      </p>
      {street ? <p className="mt-1 text-sm leading-relaxed text-[var(--color-ink)]">{street}</p> : null}
      {region || address.country ? (
        <p className="mt-1 text-xs leading-relaxed text-[var(--color-muted)]">
          {[region, address.country].filter((v) => v && v.trim()).join(" · ")}
        </p>
      ) : null}
    </div>
  );
}

function formatCompactDeliveryAddress(a: ShippingAddressRow | null): string {
  if (!a) return "Select delivery address";
  const recipient = a.recipientName?.trim() || "Selected Address";
  const pincode = a.postalCode?.trim();
  if (pincode) return `${recipient}, ${pincode}`;
  const parts = [recipient, a.city?.trim(), a.stateRegion?.trim()].filter(Boolean);
  return parts.join(", ") || "Selected Address";
}

// eslint-disable-next-line max-lines-per-function
export default function BagPage() {
  const router = useRouter();
  const { status } = useSession();
  const { openLogin } = useStorefrontLogin();
  const { cartLines, cartLoading, decCart, incCart, removeCart, toggleWish, wishlist, addToCart } = useStorefront();
  const { paymentMessage, paymentLoading, runCheckout } = useRazorpayCheckout();
  const reduceMotion = !!useReducedMotion();

  const [selectedLineIds, setSelectedLineIds] = useState<Set<string>>(new Set());
  const [openSizeForId, setOpenSizeForId] = useState<string | null>(null);
  const [catalogSizes, setCatalogSizes] = useState<CatalogSize[]>([]);

  const [addresses, setAddresses] = useState<ShippingAddressRow[]>([]);
  const [addressesLoading, setAddressesLoading] = useState(false);
  const [selectedAddressId, setSelectedAddressId] = useState<string | null>(null);
  const [addressPickerOpen, setAddressPickerOpen] = useState(false);
  const [addAddressOpen, setAddAddressOpen] = useState(false);
  const [savingAddress, setSavingAddress] = useState(false);
  const [addressError, setAddressError] = useState<string | null>(null);
  const addressErrorId = useId();
  const addAddressTriggerRef = useRef<HTMLElement | null>(null);
  const addAddressFirstInputRef = useRef<HTMLInputElement | null>(null);
  const orderSummaryRef = useRef<HTMLDivElement | null>(null);
  const [newAddress, setNewAddress] = useState<AddressFormState>({
    recipientName: "",
    phoneNumber: "",
    country: "India",
    stateRegion: "",
    city: "",
    postalCode: "",
    road: "",
    apartmentNoOrName: "",
  });

  const [checkoutRevalidating, setCheckoutRevalidating] = useState(false);

  const selectedLines = useMemo(
    () => cartLines.filter((line) => selectedLineIds.has(line.id)),
    [cartLines, selectedLineIds]
  );
  const selectedCount = useMemo(
    () => selectedLines.reduce((sum, line) => sum + line.qty, 0),
    [selectedLines]
  );
  const selectedSubtotal = useMemo(
    () =>
      selectedLines.reduce(
        (sum, line) => sum + line.qty * ((line.product.pricePaise ?? Math.round(line.product.price * 100)) / 100),
        0
      ),
    [selectedLines]
  );

  const {
    couponInput,
    setCouponInput,
    appliedCouponCode,
    couponMessage,
    setCouponMessage,
    couponApplying,
    discountAmount,
    setDiscountAmount,
    activeOffers,
    offersLoading,
    applyCouponCode,
    handleApplyCoupon,
    handleRemoveCoupon,
  } = useCouponFlow(status, selectedSubtotal * 100);
  const [paymentMode, setPaymentMode] = useState<"prepaid" | "cod">("prepaid");
  const [orderSummaryInView, setOrderSummaryInView] = useState(false);
  const cartSignature = useMemo(
    () => cartLines.map((line) => `${line.id}:${line.qty}`).join("|"),
    [cartLines]
  );

  const previousLineIdsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const currentIds = new Set(cartLines.map((line) => line.id));
    const previousIds = previousLineIdsRef.current;
    setSelectedLineIds((prev) => {
      const next = new Set([...prev].filter((id) => currentIds.has(id)));
      for (const line of cartLines) {
        if (!previousIds.has(line.id)) next.add(line.id);
      }
      return next;
    });
    previousLineIdsRef.current = currentIds;
  }, [cartLines]);

  useEffect(() => {
    const summaryNode = orderSummaryRef.current;
    if (!summaryNode || typeof IntersectionObserver === "undefined") return;

    const observer = new IntersectionObserver(
      ([entry]) => setOrderSummaryInView(entry.isIntersecting),
      {
        root: null,
        rootMargin: "0px 0px -28% 0px",
        threshold: 0.12,
      },
    );

    observer.observe(summaryNode);
    return () => observer.disconnect();
  }, [cartLines.length]);

  useEffect(() => {
    const sessionId = getGuestSessionId();
    if (!sessionId) return;
    void fetch("/api/sizes", { headers: { "x-session-id": sessionId } })
      .then((response) => response.json())
      .then((data: { sizes?: CatalogSize[] }) => setCatalogSizes(data.sizes ?? []))
      .catch(() => setCatalogSizes([]));
  }, []);

  const loadAddresses = useCallback(async () => {
    if (status !== "authenticated") return;
    setAddressesLoading(true);
    try {
      const list = await fetchApiEnvelope<ShippingAddressRow[]>("/api/account/addresses", { cache: "no-store" });
      setAddresses(list);
      setSelectedAddressId((prev) => {
        if (prev && list.some((a) => a.shippingAddressId === prev)) return prev;
        return list.find((a) => a.isDefault)?.shippingAddressId ?? list[0]?.shippingAddressId ?? null;
      });
    } catch {
      setAddresses([]);
      setSelectedAddressId(null);
    } finally {
      setAddressesLoading(false);
    }
  }, [status]);

  useEffect(() => {
    void loadAddresses();
  }, [loadAddresses]);

  const selectedAddress = useMemo(
    () => addresses.find((a) => a.shippingAddressId === selectedAddressId) ?? null,
    [addresses, selectedAddressId]
  );

  const { shippingAmount, shippingLoading, shippingNote, refreshEstimate } = useShippingEstimate({
    status,
    selectedAddressId,
    cartLinesLength: cartLines.length,
    selectedLineIds,
    appliedCouponCode,
    selectedSubtotal,
    cartSignature,
    setCouponMessage,
    setDiscountAmount,
  });

  const allSelected = cartLines.length > 0 && selectedLineIds.size === cartLines.length;

  const addressValid = useMemo(
    () =>
      addressInputSchema.safeParse({
        recipientName: newAddress.recipientName.trim() || null,
        phoneNumber: newAddress.phoneNumber.trim() || null,
        country: newAddress.country.trim(),
        stateRegion: newAddress.stateRegion.trim(),
        city: newAddress.city.trim(),
        postalCode: newAddress.postalCode.replace(/\D/g, "").slice(0, 6),
        road: newAddress.road.trim(),
        apartmentNoOrName: newAddress.apartmentNoOrName.trim() || null,
      }).success,
    [newAddress]
  );

  const handleSaveAddress = async () => {
    if (!addressValid) {
      setAddressError("Please enter all required address details correctly.");
      return;
    }
    if (savingAddress) return;
    setAddressError(null);
    setSavingAddress(true);
    try {
      const payload = {
        recipientName: newAddress.recipientName.trim() || null,
        phoneNumber: newAddress.phoneNumber.trim() || null,
        country: newAddress.country.trim(),
        stateRegion: newAddress.stateRegion.trim(),
        city: newAddress.city.trim(),
        postalCode: newAddress.postalCode.replace(/\D/g, "").slice(0, 6),
        road: newAddress.road.trim(),
        apartmentNoOrName: newAddress.apartmentNoOrName.trim() || null,
        isDefault: addresses.length === 0,
      };
      const created = await fetchApiEnvelope<ShippingAddressRow>("/api/account/addresses", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ input: payload }),
      });
      closeAddAddressDialog();
      setNewAddress({
        recipientName: "",
        phoneNumber: "",
        country: "India",
        stateRegion: "",
        city: "",
        postalCode: "",
        road: "",
        apartmentNoOrName: "",
      });
      await loadAddresses();
      if (created?.shippingAddressId) {
        setSelectedAddressId(created.shippingAddressId);
      }
    } catch (e) {
      const message = e instanceof Error ? e.message : "Failed to save address";
      setAddressError(message);
    } finally {
      setSavingAddress(false);
    }
  };

  const openAddAddressDialog = useCallback((trigger?: HTMLElement | null) => {
    addAddressTriggerRef.current = trigger ?? null;
    setAddressError(null);
    setAddAddressOpen(true);
  }, []);

  const closeAddAddressDialog = useCallback(() => {
    setAddAddressOpen(false);
    setAddressError(null);
    window.setTimeout(() => addAddressTriggerRef.current?.focus(), 0);
  }, []);

  const makeDefaultAddress = useCallback(async (address: ShippingAddressRow) => {
    await fetchApiEnvelope<ShippingAddressRow>("/api/account/addresses", {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        input: {
          shippingAddressId: address.shippingAddressId,
          recipientName: address.recipientName ?? null,
          phoneNumber: address.phoneNumber ?? null,
          country: address.country,
          stateRegion: address.stateRegion,
          city: address.city,
          postalCode: address.postalCode,
          road: address.road ?? "",
          apartmentNoOrName: address.apartmentNoOrName ?? null,
          isDefault: true,
        },
      }),
    });
  }, []);

  const handleCheckout = async () => {
    if (paymentLoading || checkoutRevalidating) return;
    if (status !== "authenticated") {
      openLogin("/bag");
      return;
    }
    if (!selectedAddressId) {
      setAddressPickerOpen(true);
      return;
    }

    // One final live check right before payment. `couponMessage`/`discountAmount` in state can be
    // stale (e.g. an admin deactivated the coupon while this tab sat open, or nothing has
    // re-triggered the debounced effect) — never send the customer into Razorpay with a total
    // that's about to change under them. Use the just-fetched result directly rather than state,
    // since setState from refreshEstimate won't be visible in this closure until the next render.
    setCheckoutRevalidating(true);
    const freshRow = await refreshEstimate();
    setCheckoutRevalidating(false);
    if (appliedCouponCode && freshRow?.note) {
      return;
    }

    void runCheckout({
      shippingAddressId: selectedAddressId,
      selectedCartLineIds: [...selectedLineIds],
      couponCode: appliedCouponCode && !freshRow?.note ? appliedCouponCode : undefined,
      paymentMode,
      onSuccess: ({ orderId, checkoutState }) => {
        const params = new URLSearchParams();
        params.set("orderId", orderId);
        params.set("payment", checkoutState === "cod" ? "cod" : "paid");
        router.push(`/checkout/success?${params.toString()}`);
      },
      onPending: ({ orderId }) => {
        const params = new URLSearchParams();
        params.set("orderId", orderId);
        params.set("payment", "pending");
        router.push(`/checkout/success?${params.toString()}`);
      },
      onNeedsReview: ({ orderId }) => {
        const params = new URLSearchParams();
        params.set("orderId", orderId);
        params.set("payment", "needs_review");
        router.push(`/checkout/success?${params.toString()}`);
      },
      onFailure: ({ orderId, reason }) => {
        const params = new URLSearchParams();
        if (orderId) params.set("orderId", orderId);
        if (reason) params.set("reason", reason);
        router.push(`/checkout/failed?${params.toString()}`);
      },
    });
  };

  return (
    <div className="storefront-page bg-[var(--background)] text-[var(--foreground)]">
      <main
        className="storefront-page-content mx-auto w-full max-w-[1600px] px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]"
      >
        <h1 className="sr-only">Your Shopping Bag</h1>
        {cartLoading && cartLines.length === 0 ? <BagSkeleton /> : cartLines.length === 0 ? (
          <BagEmptyState />
        ) : (
          <>
            <SectionHeader title="Review Your Selection" className="pb-4 lg:pb-5" />

            <div className="mt-6 grid grid-cols-[minmax(0,1fr)] items-start gap-6 lg:grid-cols-[minmax(0,1fr)_400px]">
              <div className="min-w-0 space-y-4">
                <section className="rounded-lg border border-[var(--color-line)] bg-[var(--color-surface)] p-4 shadow-[var(--shadow-subtle)] lg:p-6">
                  <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-[var(--color-muted)]">
                    Delivery & Payment
                  </p>

                  <div className="mt-3 flex flex-col gap-3 border-b border-[var(--color-line)] pb-4 lg:flex-row lg:items-start lg:justify-between">
                    <div className="min-w-0 flex-1">
                      {status === "loading" || (addressesLoading && addresses.length === 0) ? <RowsSkeleton label="Loading delivery address" rows={1} /> : <>
                      <p className="text-sm leading-relaxed text-[var(--color-ink)] lg:hidden">
                        {status === "authenticated"
                          ? formatCompactDeliveryAddress(selectedAddress)
                          : "Sign in to choose a delivery address"}
                      </p>
                      <div className="hidden lg:block">
                        {status === "authenticated" ? (
                          <AddressBlock address={selectedAddress} />
                        ) : (
                          <p className="text-sm text-[var(--color-ink)]">Sign in to choose a delivery address</p>
                        )}
                      </div>
                      </>}
                    </div>
                    <div className="flex shrink-0 items-center gap-3 text-[11px] font-semibold uppercase tracking-[0.14em]">
                      {status === "authenticated" ? (
                        <>
                          <button
                            type="button"
                            onClick={() => setAddressPickerOpen(true)}
                            className="inline-flex min-h-11 items-center text-[var(--color-green)] underline decoration-[var(--color-gold)] decoration-1 underline-offset-4 hover:text-[var(--color-green-2)]"
                          >
                            Change
                          </button>
                          <span className="text-[var(--color-line-strong)]" aria-hidden="true">
                            |
                          </span>
                          <button
                            type="button"
                            onClick={(event) => openAddAddressDialog(event.currentTarget)}
                            className="inline-flex min-h-11 items-center text-[var(--color-green)] underline decoration-[var(--color-gold)] decoration-1 underline-offset-4 hover:text-[var(--color-green-2)]"
                          >
                            Add New
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          onClick={() => openLogin("/bag")}
                          className="inline-flex min-h-11 items-center text-[var(--color-green)] underline decoration-[var(--color-gold)] decoration-1 underline-offset-4 hover:text-[var(--color-green-2)]"
                        >
                          Sign In
                        </button>
                      )}
                    </div>
                  </div>

                  <div className="mt-4">
                    <p className="text-[10px] font-semibold uppercase tracking-[0.16em] text-[var(--color-muted)]">
                      Payment Mode
                    </p>
                    <div className="mt-2 inline-flex w-full gap-1 rounded-full border border-[var(--color-line)] bg-[var(--color-surface-soft)] p-1 lg:w-auto">
                      <button
                        type="button"
                        disabled={paymentLoading}
                        onClick={() => setPaymentMode("prepaid")}
                        aria-pressed={paymentMode === "prepaid"}
                        className={cn(
                          "min-h-11 flex-1 rounded-full px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.14em] transition-colors disabled:opacity-50 lg:flex-none",
                          paymentMode === "prepaid"
                            ? "bg-[var(--color-green)] text-white shadow-[var(--shadow-subtle)]"
                            : "text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                        )}
                      >
                        Prepaid
                      </button>
                      <button
                        type="button"
                        disabled={paymentLoading}
                        onClick={() => setPaymentMode("cod")}
                        aria-pressed={paymentMode === "cod"}
                        className={cn(
                          "min-h-11 flex-1 rounded-full px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.14em] transition-colors disabled:opacity-50 lg:flex-none",
                          paymentMode === "cod"
                            ? "bg-[var(--color-green)] text-white shadow-[var(--shadow-subtle)]"
                            : "text-[var(--color-muted)] hover:text-[var(--color-ink)]"
                        )}
                      >
                        Cash on Delivery
                      </button>
                    </div>
                  </div>
                </section>

                <BagContent
                  cartLines={cartLines}
                  selectedLineIds={selectedLineIds}
                  allSelected={allSelected}
                  catalogSizes={catalogSizes}
                  openSizeForId={openSizeForId}
                  reduceMotion={reduceMotion}
                  wishlist={wishlist}
                  onToggleAll={() =>
                    setSelectedLineIds(allSelected ? new Set() : new Set(cartLines.map((line) => line.id)))
                  }
                  onToggleOne={(id) =>
                    setSelectedLineIds((prev) => {
                      const next = new Set(prev);
                      if (next.has(id)) next.delete(id);
                      else next.add(id);
                      return next;
                    })
                  }
                  onSetOpenSizeForId={setOpenSizeForId}
                  onDecCart={decCart}
                  onIncCart={incCart}
                  onRemoveCart={removeCart}
                  onToggleWish={toggleWish}
                  onAddToCart={addToCart}
                />
              </div>

              <div ref={orderSummaryRef} className="min-w-0">
                <OrderSummaryPanel
                  cartLines={selectedLines}
                  cartSubtotal={selectedSubtotal}
                  cartCount={selectedCount}
                  shippingAmount={shippingAmount}
                  shippingLoading={shippingLoading}
                  shippingNote={shippingNote || paymentMessage}
                  discountAmount={discountAmount}
                  couponInput={couponInput}
                  onCouponInputChange={setCouponInput}
                  appliedCouponCode={appliedCouponCode}
                  couponMessage={couponMessage}
                  couponApplying={couponApplying}
                  onApplyCoupon={handleApplyCoupon}
                  onRemoveCoupon={handleRemoveCoupon}
                  activeOffers={activeOffers}
                  offersLoading={offersLoading}
                  onSelectOffer={applyCouponCode}
                  checkoutLoading={paymentLoading || checkoutRevalidating}
                  showMobileCheckoutCta={orderSummaryInView}
                  onCheckout={handleCheckout}
                />
              </div>
            </div>
          </>
        )}
      </main>

      {cartLines.length > 0 && (
        <BagMobileCheckoutBar
          selectedSubtotal={selectedSubtotal}
          shippingAmount={shippingAmount}
          discountAmount={discountAmount}
          selectedCount={selectedCount}
          checkoutLoading={paymentLoading || checkoutRevalidating}
          visible={!orderSummaryInView}
          onCheckout={handleCheckout}
        />
      )}

      <Dialog open={addressPickerOpen} onOpenChange={setAddressPickerOpen}>
        <DialogContent title="Choose address" className="max-w-xl">
          <div className="space-y-2">
            {addressesLoading ? <RowsSkeleton label="Loading addresses" rows={3} /> : addresses.length === 0 ? (
              <p className="text-sm text-[#615A50]">No saved addresses yet.</p>
            ) : (
              addresses.map((a) => (
                <button
                  key={a.shippingAddressId}
                  type="button"
                  onClick={() => {
                    setSelectedAddressId(a.shippingAddressId);
                    void makeDefaultAddress(a)
                      .catch(() => undefined)
                      .finally(() => {
                        setAddressPickerOpen(false);
                        void loadAddresses();
                      });
                  }}
                  className={`w-full rounded-xl border p-3 text-left ${
                    selectedAddressId === a.shippingAddressId ? "border-[var(--color-green)] bg-[var(--color-green)]/[0.06]" : "border-[var(--color-green)]/10 bg-white"
                  }`}
                >
                  <AddressBlock address={a} />
                </button>
              ))
            )}
            <button
              type="button"
              onClick={(event) => {
                setAddressPickerOpen(false);
                openAddAddressDialog(event.currentTarget);
              }}
              className="mt-2 rounded-md border border-[var(--color-gold)] bg-[var(--color-surface-soft)] px-4 py-2 text-xs font-semibold uppercase tracking-[0.14em] text-[var(--color-green)]"
            >
              Add new address
            </button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog
        open={addAddressOpen}
        onOpenChange={(open) => {
          if (open) {
            setAddAddressOpen(true);
            return;
          }
          closeAddAddressDialog();
        }}
      >
        <DialogContent
          title="Add new address"
          className="max-w-xl"
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            addAddressFirstInputRef.current?.focus();
          }}
        >
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void handleSaveAddress();
            }}
          >
            <div className="grid gap-3 lg:grid-cols-2">
              <div className="lg:col-span-2">
                <label htmlFor="bag-address-recipient-name" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Full name
                </label>
                <input
                  ref={addAddressFirstInputRef}
                  id="bag-address-recipient-name"
                  value={newAddress.recipientName}
                  onChange={(e) => setNewAddress((p) => ({ ...p, recipientName: e.target.value }))}
                  placeholder="Recipient name"
                  autoComplete="name"
                  aria-invalid={Boolean(addressError) && !newAddress.recipientName.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div className="lg:col-span-2">
                <label htmlFor="bag-address-phone" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Phone
                </label>
                <input
                  id="bag-address-phone"
                  value={newAddress.phoneNumber}
                  onChange={(e) => setNewAddress((p) => ({ ...p, phoneNumber: e.target.value }))}
                  placeholder="Phone number"
                  autoComplete="tel"
                  inputMode="tel"
                  aria-invalid={Boolean(addressError) && !newAddress.phoneNumber.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div className="lg:col-span-2">
                <label htmlFor="bag-address-line1" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Address line
                </label>
                <input
                  id="bag-address-line1"
                  value={newAddress.road}
                  onChange={(e) => setNewAddress((p) => ({ ...p, road: e.target.value }))}
                  placeholder="Road / street"
                  autoComplete="address-line1"
                  aria-invalid={Boolean(addressError) && !newAddress.road.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div className="lg:col-span-2">
                <label htmlFor="bag-address-line2" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Apartment / house (optional)
                </label>
                <input
                  id="bag-address-line2"
                  value={newAddress.apartmentNoOrName}
                  onChange={(e) => setNewAddress((p) => ({ ...p, apartmentNoOrName: e.target.value }))}
                  placeholder="Apartment / house (optional)"
                  autoComplete="address-line2"
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div>
                <label htmlFor="bag-address-city" className="mb-1 block text-xs font-medium text-[#615A50]">
                  City
                </label>
                <input
                  id="bag-address-city"
                  value={newAddress.city}
                  onChange={(e) => setNewAddress((p) => ({ ...p, city: e.target.value }))}
                  placeholder="City"
                  autoComplete="address-level2"
                  aria-invalid={Boolean(addressError) && !newAddress.city.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div>
                <label htmlFor="bag-address-state" className="mb-1 block text-xs font-medium text-[#615A50]">
                  State
                </label>
                <input
                  id="bag-address-state"
                  value={newAddress.stateRegion}
                  onChange={(e) => setNewAddress((p) => ({ ...p, stateRegion: e.target.value }))}
                  placeholder="State / region"
                  autoComplete="address-level1"
                  aria-invalid={Boolean(addressError) && !newAddress.stateRegion.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div>
                <label htmlFor="bag-address-country" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Country
                </label>
                <input
                  id="bag-address-country"
                  value={newAddress.country}
                  onChange={(e) => setNewAddress((p) => ({ ...p, country: e.target.value }))}
                  placeholder="Country"
                  autoComplete="country-name"
                  aria-invalid={Boolean(addressError) && !newAddress.country.trim()}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
              <div>
                <label htmlFor="bag-address-postal-code" className="mb-1 block text-xs font-medium text-[#615A50]">
                  Postal code
                </label>
                <input
                  id="bag-address-postal-code"
                  value={newAddress.postalCode}
                  onChange={(e) => setNewAddress((p) => ({ ...p, postalCode: e.target.value.replace(/\D/g, "").slice(0, 6) }))}
                  placeholder="Pincode"
                  autoComplete="postal-code"
                  inputMode="numeric"
                  aria-invalid={Boolean(addressError) && newAddress.postalCode.replace(/\D/g, "").slice(0, 6).length !== 6}
                  aria-describedby={addressError ? addressErrorId : undefined}
                  className="h-10 w-full rounded-lg border border-[var(--color-green)]/20 px-3 text-sm"
                />
              </div>
            </div>
            <p
              id={addressErrorId}
              className={addressError ? "mt-3 text-sm text-red-700" : "sr-only"}
              role="alert"
              aria-live="assertive"
            >
              {addressError ?? ""}
            </p>
            <div className="mt-4 flex gap-2">
              <button
                type="submit"
                disabled={savingAddress}
                className="rounded-md border border-[var(--color-green)] bg-[var(--color-green)] px-5 py-2 text-xs font-semibold uppercase tracking-[0.14em] text-white disabled:opacity-50"
              >
                {savingAddress ? "Saving..." : "Save address"}
              </button>
              <button
                type="button"
                onClick={closeAddAddressDialog}
                className="rounded-md border border-[var(--color-line)] px-5 py-2 text-xs font-semibold uppercase tracking-[0.14em] text-[var(--color-ink)]"
              >
                Cancel
              </button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
