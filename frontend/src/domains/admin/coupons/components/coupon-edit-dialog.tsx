"use client";

import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AdminField } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { toLocalInput, toRfc3339FromLocalInput } from "@/domains/admin/coupons/coupon-dates";
import { validatedWholeNumber } from "@/lib/admin-form-validation";
import { updateCouponAdmin, type AdminCouponRow } from "@/lib/admin-coupons";

/** Empty means no limit, which the server spells as 0. */
const limit = (value: string, label: string) => (value.trim() ? validatedWholeNumber(value, label) : 0);

function CouponEditForm({ coupon, onClose }: { coupon: AdminCouponRow; onClose: () => void }) {
  const queryClient = useQueryClient();
  const savedEnd = coupon.endsAt ? toLocalInput(new Date(coupon.endsAt)) : "";
  const [usageLimit, setUsageLimit] = useState(String(coupon.usageLimit ?? ""));
  const [maxUsesPerCustomer, setMaxUsesPerCustomer] = useState(String(coupon.maxUsesPerCustomer ?? ""));
  const [endsAt, setEndsAt] = useState(savedEnd);

  const save = useMutation({
    mutationFn: async () => {
      const newEnd = endsAt.trim() ? toRfc3339FromLocalInput(endsAt) : "";
      if (newEnd && new Date(newEnd) <= new Date(coupon.startsAt)) throw new Error("The end date must be after the start date.");
      await updateCouponAdmin({
        couponId: coupon.couponId,
        usageLimit: limit(usageLimit, "Total uses"),
        maxUsesPerCustomer: limit(maxUsesPerCustomer, "Uses per customer"),
        ...(endsAt === savedEnd ? {} : { endsAt: newEnd }),
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["admin", "coupons"] });
      onClose();
    },
  });

  return (
    <form
      noValidate
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        save.mutate();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <AdminField label="Total uses">
          <Input inputMode="numeric" maxLength={10} placeholder="No limit" value={usageLimit} onChange={(e) => setUsageLimit(e.target.value)} />
        </AdminField>
        <AdminField label="Uses per customer">
          <Input inputMode="numeric" maxLength={10} placeholder="No limit" value={maxUsesPerCustomer} onChange={(e) => setMaxUsesPerCustomer(e.target.value)} />
        </AdminField>
        <AdminField label="Ends at">
          <Input type="datetime-local" value={endsAt} onChange={(e) => setEndsAt(e.target.value)} />
        </AdminField>
      </div>
      <p className="text-sm text-[var(--color-muted)]">
        Used {coupon.usageCount ?? 0} {coupon.usageCount === 1 ? "time" : "times"} so far. Leave a box empty for no limit or no end date.
      </p>
      {save.isError ? (
        <p data-error="true" className="text-sm text-[var(--color-error)]" role="alert">
          {save.error.message || "Failed to save the coupon."}
        </p>
      ) : null}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={save.isPending}>{save.isPending ? "Saving…" : "Save changes"}</Button>
        <Button type="button" variant="outline" disabled={save.isPending} onClick={onClose}>Cancel</Button>
      </div>
    </form>
  );
}

export function CouponEditDialog({ coupon, onClose }: { coupon: AdminCouponRow | null; onClose: () => void }) {
  return (
    <Dialog open={coupon !== null} onOpenChange={(open) => { if (!open) onClose(); }}>
      {coupon ? (
        <DialogContent title={`Edit ${coupon.code}`} titleClassName="break-all" className="max-w-lg">
          <CouponEditForm key={coupon.couponId} coupon={coupon} onClose={onClose} />
        </DialogContent>
      ) : null}
    </Dialog>
  );
}
