"use client";

import { useState } from "react";
import { Dialog, DialogContent } from "@/components/ui/dialog";

import { couponAudienceLabel, couponDiscountLabel, shortRupees } from "@/lib/coupon-label";
import type { ActiveCouponRow } from "@/lib/active-coupons";
import { Button } from "@/components/ui/button";

function describeConditions(coupon: ActiveCouponRow): string | null {
  const minimum = coupon.minOrderValuePaise ? `on orders above ${shortRupees(coupon.minOrderValuePaise)}` : null;
  // The list already leaves out coupons this account can't use, so a loyalty coupon here is earned.
  const audience = coupon.minDeliveredOrders ? "Thank you for your loyalty" : couponAudienceLabel(coupon);
  return [minimum, audience].filter(Boolean).join(" · ") || null;
}

interface AvailableOffersListProps {
  offers: ActiveCouponRow[];
  isLoading: boolean;
  appliedCouponCode?: string | null;
  onSelect: (code: string) => void;
}

/** "Available offers" — lets a customer browse currently-usable coupons instead of needing to
 * already know a code. Applying still runs the same real eligibility checks as typing a code by
 * hand; this list is just a discovery convenience. */
export function AvailableOffersList({ offers, isLoading, appliedCouponCode, onSelect }: AvailableOffersListProps) {
  const [open, setOpen] = useState(false);
  // The link simply appears once offers arrive; a placeholder here would only add noise.
  if (isLoading || offers.length === 0) return null;

  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className="min-h-11 text-sm text-[var(--color-green)] hover:underline">Check offers</button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent title="Check offers" className="max-w-lg" contentClassName="max-h-[65dvh] overflow-y-auto overscroll-contain touch-pan-y">
      <ul className="space-y-2">
        {offers.map((offer) => {
          const isApplied = appliedCouponCode === offer.code;
          const conditions = describeConditions(offer);
          return (
            <li
              key={offer.couponId}
              className="flex items-center justify-between gap-3 rounded-md border border-dashed border-[var(--color-line)] px-3 py-2"
            >
              <div className="min-w-0">
                <p className="break-words text-sm font-semibold text-[var(--color-ink)]">{offer.code}</p>
                <p className="mt-0.5 text-sm text-[var(--color-green)]">{couponDiscountLabel(offer)}</p>
                {conditions ? <p className="mt-0.5 text-xs text-[var(--color-muted)]">{conditions}</p> : null}
              </div>
              <Button
                type="button"
                onClick={() => { onSelect(offer.code); setOpen(false); }}
                disabled={isApplied}
                variant="outline" size="sm" className="shrink-0"
              >
                {isApplied ? "Applied" : "Apply"}
              </Button>
            </li>
          );
        })}
      </ul>
        </DialogContent>
      </Dialog>
    </>
  );
}
