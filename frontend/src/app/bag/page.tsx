"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { useReducedMotion } from "framer-motion";
import { useSession } from "next-auth/react";
import { AddressBlock } from "@/components/address-block";
import { useToast } from "@/components/ui/toast";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { AddressForm, EMPTY_ADDRESS, parseAddressForm } from "@/components/address-form";
import type { AddressFormState } from "@/domains/profile/types";
import { SectionHeader } from "@/components/ui/page-shell";
import { cn } from "@/lib/utils";
import { useStorefront } from "@/context/storefront-context";
import { useStorefrontLogin } from "@/context/storefront-login-context";
import { getGuestSessionId } from "@/lib/session";
import { fetchApiEnvelope } from "@/lib/api-envelope";
import { BagEmptyState } from "@/domains/bag/components/bag-empty-state";
import {
  DeliverySection, PaymentSection, checkoutNote, type PaymentMode, type ShippingAddressRow,
} from "@/domains/bag/components/bag-delivery-payment";
import { BagContent } from "@/domains/bag/components/bag-content";
import { BagMobileCheckoutBar } from "@/domains/bag/components/bag-mobile-checkout-bar";
import { OrderSummaryPanel } from "@/domains/bag/components/order-summary-panel";
import { useRazorpayCheckout } from "@/hooks/use-razorpay-checkout";
import { useCouponFlow } from "@/domains/bag/hooks/use-coupon-flow";
import { useShippingEstimate } from "@/domains/bag/hooks/use-shipping-estimate";
import { BagSkeleton } from "@/components/page-skeletons";
import { RowsSkeleton } from "@/components/ui/skeleton";
import { Button } from "@/components/ui/button";
import { CheckIcon, stockProblem } from "@/domains/bag/components/bag-shared";
import { quantityInBag } from "@/lib/order-limit";
import { checkoutResultHandlers } from "@/lib/checkout-result";

type CatalogSize = { sizeId: string; sizeName: string };

// eslint-disable-next-line max-lines-per-function
export default function BagPage() {
  const router = useRouter();
  const { status } = useSession();
  const { openLogin } = useStorefrontLogin();
  const { showToast } = useToast();
  const { cartLines, cartLoading, decCart, incCart, removeCart, toggleWish, wishlist, addToCart } = useStorefront();
  const { paymentMessage, paymentError, paymentLoading, runCheckout } = useRazorpayCheckout();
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
  const deliveryButtonRef = useRef<HTMLButtonElement | null>(null);
  const checkoutRef = useRef<HTMLDivElement | null>(null);
  const [newAddress, setNewAddress] = useState<AddressFormState>(EMPTY_ADDRESS);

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
  const [paymentMode, setPaymentMode] = useState<PaymentMode>("prepaid");
  // Coupons work with online payment only. The code is kept, so switching back restores it.
  const activeCouponCode = paymentMode === "prepaid" ? appliedCouponCode : null;
  const activeDiscount = activeCouponCode ? discountAmount : 0;
  const [checkoutInView, setCheckoutInView] = useState(false);
  const cartSignature = useMemo(
    () => cartLines.map((line) => `${line.id}:${line.qty}`).join("|"),
    [cartLines]
  );

  // Sold-out lines, and more than the limit per order, can't be ordered, so they never join the selection.
  const availableLines = useMemo(
    () => cartLines.filter((line) => !stockProblem(line, quantityInBag(cartLines, line.product.id))),
    [cartLines]
  );
  const previousLineIdsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const currentIds = new Set(availableLines.map((line) => line.id));
    const previousIds = previousLineIdsRef.current;
    setSelectedLineIds((prev) => {
      const next = new Set([...prev].filter((id) => currentIds.has(id)));
      for (const line of availableLines) {
        if (!previousIds.has(line.id)) next.add(line.id);
      }
      return next;
    });
    previousLineIdsRef.current = currentIds;
  }, [availableLines]);

  useEffect(() => {
    // The bar at the bottom of the screen steps aside once the page's own checkout button shows.
    const checkoutNode = checkoutRef.current;
    if (!checkoutNode || typeof IntersectionObserver === "undefined") return;

    const observer = new IntersectionObserver(
      ([entry]) => setCheckoutInView(entry.isIntersecting),
      {
        root: null,
        rootMargin: "0px 0px -96px 0px",
        threshold: 0.5,
      },
    );

    observer.observe(checkoutNode);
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
      showToast({ variant: "error", title: "Addresses", description: "Could not load saved addresses. Please try again." });
      setAddresses([]);
      setSelectedAddressId(null);
    } finally {
      setAddressesLoading(false);
    }
  }, [status, showToast]);

  useEffect(() => {
    void loadAddresses();
  }, [loadAddresses]);

  const selectedAddress = useMemo(
    () => addresses.find((a) => a.shippingAddressId === selectedAddressId) ?? null,
    [addresses, selectedAddressId]
  );

  const { shippingAmount, shippingQuoted, shippingLoading, shippingNote, shippingError, refreshEstimate } = useShippingEstimate({
    status,
    selectedAddressId,
    cartLinesLength: cartLines.length,
    selectedLineIds,
    appliedCouponCode: activeCouponCode,
    selectedSubtotal,
    cartSignature,
    setCouponMessage,
    setDiscountAmount,
  });

  const allSelected = selectedLineIds.size > 0 && selectedLineIds.size === availableLines.length;

  const handleSaveAddress = async () => {
    const parsed = parseAddressForm(newAddress);
    if (!parsed.success || savingAddress) return;
    setAddressError(null);
    setSavingAddress(true);
    try {
      const payload = { ...parsed.data, isDefault: addresses.length === 0 };
      const created = await fetchApiEnvelope<ShippingAddressRow>("/api/account/addresses", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ input: payload }),
      });
      closeAddAddressDialog();
      setNewAddress(EMPTY_ADDRESS);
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

  const openAddAddressDialog = useCallback(() => {
    setAddressError(null);
    setAddAddressOpen(true);
  }, []);

  const closeAddAddressDialog = useCallback(() => {
    setAddAddressOpen(false);
    setAddressError(null);
    window.setTimeout(() => deliveryButtonRef.current?.focus(), 0);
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
      if (addresses.length === 0 && !addressesLoading) openAddAddressDialog();
      else setAddressPickerOpen(true);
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
    if (activeCouponCode && freshRow?.note) {
      return;
    }

    void runCheckout({
      shippingAddressId: selectedAddressId,
      selectedCartLineIds: [...selectedLineIds],
      couponCode: activeCouponCode ?? undefined,
      paymentMode,
      ...checkoutResultHandlers(router.push),
    });
  };

  return (
    <div className="storefront-page bg-[var(--background)] text-[var(--foreground)]">
      <main
        className="storefront-page-content mx-auto w-full max-w-[1200px] px-[var(--gutter-mobile)] lg:px-[var(--gutter-tablet)]"
      >
        {cartLoading && cartLines.length === 0 ? <BagSkeleton /> : cartLines.length === 0 ? (
          <BagEmptyState />
        ) : (
          <>
            <SectionHeader headingAs="h1" title="Your Bag" className="border-b-0 pb-4 lg:pb-5" />

            <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-4 lg:grid-cols-[minmax(0,1fr)_24rem] lg:gap-8">
              <BagContent
                cartLines={cartLines}
                selectedLineIds={selectedLineIds}
                allSelected={allSelected}
                catalogSizes={catalogSizes}
                openSizeForId={openSizeForId}
                reduceMotion={reduceMotion}
                wishlist={wishlist}
                onToggleAll={() =>
                  setSelectedLineIds(allSelected ? new Set() : new Set(availableLines.map((line) => line.id)))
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
              <OrderSummaryPanel
                checkoutRef={checkoutRef}
                cartSubtotal={selectedSubtotal}
                cartCount={selectedCount}
                shippingAmount={shippingAmount}
                shippingQuoted={shippingQuoted}
                shippingLoading={shippingLoading}
                shippingNote={shippingNote}
                shippingError={shippingError}
                paymentMessage={paymentMessage}
                paymentError={paymentError}
                discountAmount={activeDiscount}
                onlinePayment={paymentMode === "prepaid"}
                onPayOnline={() => {
                  setPaymentMode("prepaid");
                  // The link that was clicked goes away, so move on to the choice it made.
                  document.querySelector<HTMLElement>('[data-tab-id="prepaid"]')?.focus({ preventScroll: true });
                }}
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
                onCheckout={handleCheckout}
              >
                <DeliverySection
                  signedIn={status === "authenticated"}
                  loading={status === "loading" || (addressesLoading && addresses.length === 0)}
                  address={selectedAddress}
                  buttonRef={deliveryButtonRef}
                  onSignIn={() => openLogin("/bag")}
                  onChange={() => setAddressPickerOpen(true)}
                  onAdd={openAddAddressDialog}
                />
                <PaymentSection value={paymentMode} disabled={paymentLoading} onChange={setPaymentMode} />
              </OrderSummaryPanel>
            </div>
          </>
        )}
      </main>

      {cartLines.length > 0 && (
        <BagMobileCheckoutBar
          selectedSubtotal={selectedSubtotal}
          shippingAmount={shippingAmount}
          discountAmount={activeDiscount}
          selectedCount={selectedCount}
          checkoutLoading={paymentLoading || checkoutRevalidating}
          note={checkoutNote(selectedAddress, paymentMode)}
          visible={!checkoutInView}
          onCheckout={handleCheckout}
        />
      )}

      <Dialog open={addressPickerOpen} onOpenChange={setAddressPickerOpen}>
        <DialogContent title="Choose address" className="max-w-xl" footer={
            <Button
              type="button"
              onClick={() => {
                setAddressPickerOpen(false);
                openAddAddressDialog();
              }}
              variant="outline"
            >
              Add new address
            </Button>
        }>
          <div className="address-picker-scroll space-y-2 overflow-y-auto overscroll-contain touch-pan-y snap-y snap-mandatory" role="region" aria-label="Saved addresses" tabIndex={0}>
            {addressesLoading ? <RowsSkeleton label="Loading addresses" rows={3} /> : addresses.length === 0 ? (
              <p className="text-sm text-[var(--color-muted)]">No saved addresses yet.</p>
            ) : (
              addresses.map((a) => (
                <button
                  key={a.shippingAddressId}
                  type="button"
                  onClick={() => {
                    setSelectedAddressId(a.shippingAddressId);
                    void makeDefaultAddress(a)
                      .catch(() => showToast({ variant: "error", title: "Address", description: "Could not save your default address. Please try again." }))
                      .finally(() => {
                        setAddressPickerOpen(false);
                        void loadAddresses();
                      });
                  }}
                  aria-pressed={selectedAddressId === a.shippingAddressId}
                  className={cn(
                    "address-picker-card flex w-full shrink-0 snap-start items-start justify-between gap-3 rounded-[var(--radius-panel)] border p-4 text-left",
                    selectedAddressId === a.shippingAddressId ? "border-[var(--color-green)] bg-[var(--color-green)]/[0.06]" : "border-[var(--color-line)] bg-[var(--color-surface)] hover:border-[var(--color-gold)]"
                  )}
                >
                  <AddressBlock address={a} className="min-w-0 break-words" />
                  {selectedAddressId === a.shippingAddressId ? (
                    <span className="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-[var(--color-green)]">
                      <CheckIcon className="h-3.5 w-3.5" />
                      Selected
                    </span>
                  ) : null}
                </button>
              ))
            )}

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
          title="Add address"
          className="max-w-xl"
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            document.getElementById("bag-address-recipient-name")?.focus();
          }}
        >
          <AddressForm
            idPrefix="bag-address"
            value={newAddress}
            onChange={setNewAddress}
            error={addressError}
            saving={savingAddress}
            onSubmit={() => void handleSaveAddress()}
            onCancel={closeAddAddressDialog}
          />
        </DialogContent>
      </Dialog>
    </div>
  );
}
