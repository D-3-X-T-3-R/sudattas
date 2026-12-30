"use client";

import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { StatusBadge } from "@/components/admin/status-badge";
import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import type { AdminCouponRow } from "@/lib/admin-coupons";

function formatCouponDate(raw: string | null): string {
  if (!raw) return "N/A";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString("en-IN", { day: "2-digit", month: "short", year: "numeric" });
}

interface CouponRowProps {
  coupon: AdminCouponRow;
  isToggling: boolean;
  onToggleStatus: () => void;
  onRequestDelete: () => void;
}

export function CouponRow({ coupon, isToggling, onToggleStatus, onRequestDelete }: CouponRowProps) {
  return (
    <tr className="border-b border-[var(--color-line)] last:border-0">
      <td data-label="Code" className="py-3 pr-4 font-medium text-[var(--color-ink)]">{coupon.code}</td>
      <td data-label="Discount" className="py-3 pr-4 text-[var(--color-ink)]">
        {coupon.discountType === "percentage"
          ? <><AdminNumber value={coupon.discountValue} />% off</>
          : <><AdminAmount paise={coupon.discountValue} /> off</>}
      </td>
      <td data-label="Min order" className="py-3 pr-4 text-[var(--color-muted)]">
        {coupon.minOrderValuePaise ? <AdminAmount paise={coupon.minOrderValuePaise} /> : "N/A"}
      </td>
      <td data-label="Usage" className="py-3 pr-4 text-[var(--color-muted)]">
        <AdminNumber value={coupon.usageCount ?? 0} />
        {coupon.usageLimit ? <> / <AdminNumber value={coupon.usageLimit} /></> : null}
      </td>
      <td data-label="Status" className="py-3 pr-4">
        <StatusBadge label={coupon.status} />
      </td>
      <td data-label="Window" className="py-3 pr-4 text-[var(--color-muted)]">
        {formatCouponDate(coupon.startsAt)} &ndash; {formatCouponDate(coupon.endsAt)}
      </td>
      <td data-actions className="py-3">
        <div className="flex flex-wrap gap-1.5">
          <Button data-destructive={coupon.status === "active"} type="button" size="sm" variant="outline" disabled={isToggling} onClick={onToggleStatus}>
            {coupon.status === "active" ? "Deactivate" : "Activate"}
          </Button>
          <Button
            type="button"
            onClick={onRequestDelete}
            aria-label={`Delete coupon ${coupon.code}`}
            variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
          >
            <Trash2 className="h-4 w-4" />
          </Button>
        </div>
      </td>
    </tr>
  );
}
