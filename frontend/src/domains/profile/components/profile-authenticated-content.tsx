"use client";

import Image from "next/image";
import { LogOut, User } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { SectionHeader } from "@/components/ui/page-shell";
import { ProfileAddresses } from "@/domains/profile/components/profile-addresses";
import { ProfileDetails } from "@/domains/profile/components/profile-details";
import { ProfileNav, type ProfileNavId } from "@/domains/profile/components/profile-nav";
import { ProfileOrders } from "@/domains/profile/components/profile-orders";
import { ProfileSupport } from "@/domains/profile/components/profile-support";
import { TextAction } from "@/domains/profile/components/text-action";
import { sortOrdersLatestFirst } from "@/domains/profile/order-helpers";
import type {
  AccountOrderDetailPayload,
  AccountOrderRow,
  AccountProfileRow,
  ShippingAddressRow,
} from "@/domains/profile/order-types";
import type { AddressFormState, ProfileFormState } from "@/domains/profile/types";

type ProfileAuthenticatedContentProps = {
  displayName: string;
  displayEmail: string;
  profileImage?: string | null;
  loginMethodLabel: string;
  /** Same data already loaded to populate this page — reused for the "Download my data" export, not a fresh fetch. */
  accountProfile: AccountProfileRow | null;
  error: string | null;
  clearError: () => void;
  loadingData: boolean;
  addresses: ShippingAddressRow[];
  orders: AccountOrderRow[];
  orderDetailsById: Record<string, AccountOrderDetailPayload>;
  form: AddressFormState;
  setForm: Dispatch<SetStateAction<AddressFormState>>;
  adding: boolean;
  addAddress: () => Promise<boolean | undefined>;
  updateAddress: (shippingAddressId: string) => Promise<boolean | undefined>;
  deleteAddress: (shippingAddressId: string) => Promise<void>;
  setDefaultAddress: (shippingAddressId: string) => Promise<void>;
  profileForm: ProfileFormState;
  setProfileForm: Dispatch<SetStateAction<ProfileFormState>>;
  canSaveProfile: boolean;
  savingProfile: boolean;
  updateProfile: () => Promise<void>;
  ensureOrderDetailLoaded: (orderId: string) => Promise<void>;
  refreshOrderDetail: (orderId: string) => Promise<void>;
  cancelOrder: (orderId: string) => Promise<void>;
  cancelOrderItems: (orderId: string, orderDetailIds: string[]) => Promise<void>;
  requestReturn: (orderId: string, orderDetailIds: string[], reason: string) => Promise<void>;
  requestExchange: (
    orderId: string,
    orderDetailId: string,
    desiredVariantId: string,
    reason: string
  ) => Promise<void>;
  onSignOut: () => void;
};

export function ProfileAuthenticatedContent({
  displayName,
  displayEmail,
  profileImage,
  loginMethodLabel,
  accountProfile,
  error,
  clearError,
  loadingData,
  addresses,
  orders,
  orderDetailsById,
  form,
  setForm,
  adding,
  addAddress,
  updateAddress,
  deleteAddress,
  setDefaultAddress,
  profileForm,
  setProfileForm,
  canSaveProfile,
  savingProfile,
  updateProfile,
  ensureOrderDetailLoaded,
  refreshOrderDetail,
  cancelOrder,
  cancelOrderItems,
  requestReturn,
  requestExchange,
  onSignOut,
}: ProfileAuthenticatedContentProps) {
  const [activeNav, setActiveNav] = useState<ProfileNavId>("profile");
  const contentRef = useRef<HTMLDivElement>(null);

  // Switching tabs part-way down a long section starts the next one at its top.
  useLayoutEffect(() => {
    const content = contentRef.current;
    if (!content) return;
    const px = (value: string) => parseFloat(value) || 0;
    const start =
      px(getComputedStyle(content).scrollMarginTop) +
      px(getComputedStyle(document.documentElement).scrollPaddingTop);
    if (content.getBoundingClientRect().top < start) content.scrollIntoView?.({ block: "start" });
  }, [activeNav]);

  useEffect(() => {
    if (activeNav !== "orders" || orders.length === 0) return;
    let cancelled = false;
    const queue = sortOrdersLatestFirst(orders).map((o) => o.orderId);
    const ORDER_DETAIL_FETCH_CONCURRENCY = 4;
    let next = 0;
    async function worker() {
      while (!cancelled && next < queue.length) {
        const orderId = queue[next++];
        await ensureOrderDetailLoaded(orderId);
      }
    }
    void Promise.all(
      Array.from({ length: Math.min(ORDER_DETAIL_FETCH_CONCURRENCY, queue.length) }, worker)
    );
    return () => {
      cancelled = true;
    };
  }, [activeNav, orders, ensureOrderDetailLoaded]);

  const handleDownloadMyData = useCallback(() => {
    if (!accountProfile) return;
    const blob = new Blob([JSON.stringify(accountProfile, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `sudattas-my-data-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }, [accountProfile]);

  return (
    <div className="profile-account-shell lg:pb-16">
      <SectionHeader headingAs="h1" title="Your Profile" className="border-b-0 pb-3 lg:pb-5" />
      <div className="profile-account-grid lg:grid lg:grid-cols-[240px_minmax(0,1fr)] lg:items-start lg:gap-10">
        <aside className="profile-account-header lg:sticky lg:top-[calc(var(--site-header-h)+1.5rem)]">
          <div className="flex items-center gap-3">
            <div className="relative flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-full border border-[var(--color-gold)] bg-[var(--color-surface)] text-[var(--color-green)]">
              {profileImage ? (
                <Image src={profileImage} alt="" fill sizes="48px" className="object-cover" />
              ) : (
                <User className="h-6 w-6" strokeWidth={1.8} aria-hidden="true" />
              )}
            </div>
            <div className="min-w-0">
              <p className="truncate text-base font-semibold text-[var(--color-ink)]">{displayName}</p>
              <p className="truncate text-sm text-[var(--color-muted)]">{displayEmail}</p>
            </div>
          </div>
          <ProfileNav active={activeNav} onSelect={setActiveNav} />
          <div className="mt-4 hidden border-t border-[var(--color-line)] pt-2 lg:block">
            <TextAction onClick={onSignOut} className="gap-3 px-4 font-medium">
              <LogOut className="h-5 w-5 shrink-0" strokeWidth={1.8} aria-hidden="true" />
              Sign out
            </TextAction>
          </div>
        </aside>

        <div ref={contentRef} key={activeNav} className="profile-content min-w-0 lg:max-w-4xl lg:scroll-mt-[calc(var(--site-header-h)+1.5rem)]" data-addresses={activeNav === "addresses"}>
          {activeNav === "profile" ? (
            <ProfileDetails
              form={profileForm}
              setForm={setProfileForm}
              canSave={canSaveProfile}
              saving={savingProfile}
              onSave={() => void updateProfile()}
              loginMethodLabel={loginMethodLabel}
              canDownload={!!accountProfile}
              onDownload={handleDownloadMyData}
              onSignOut={onSignOut}
            />
          ) : null}
          {activeNav === "orders" ? (
            <ProfileOrders
              loading={loadingData}
              orders={orders}
              orderDetailsById={orderDetailsById}
              refreshOrderDetail={refreshOrderDetail}
              cancelOrder={cancelOrder}
              cancelOrderItems={cancelOrderItems}
              requestReturn={requestReturn}
              requestExchange={requestExchange}
            />
          ) : null}
          {activeNav === "addresses" ? (
            <ProfileAddresses
              loading={loadingData}
              addresses={addresses}
              form={form}
              setForm={setForm}
              error={error}
              clearError={clearError}
              saving={adding}
              addAddress={addAddress}
              updateAddress={updateAddress}
              deleteAddress={deleteAddress}
              setDefaultAddress={setDefaultAddress}
            />
          ) : null}
          {activeNav === "support" ? (
            <ProfileSupport
              displayName={displayName}
              displayEmail={displayEmail}
              orderIds={sortOrdersLatestFirst(orders).map((order) => order.orderId)}
            />
          ) : null}
        </div>
      </div>
    </div>
  );
}
