"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { DeleteEntityDialog } from "@/components/admin/delete-entity-dialog";
import { CouponCreateForm } from "@/domains/admin/coupons/components/coupon-create-form";
import { CouponEditDialog } from "@/domains/admin/coupons/components/coupon-edit-dialog";
import { CouponRow } from "@/domains/admin/coupons/components/coupon-row";
import {
  deleteCouponAdmin,
  fetchCouponsAdmin,
  updateCouponAdmin,
  type AdminCouponRow,
} from "@/lib/admin-coupons";

export default function AdminCouponsPage() {
  const queryClient = useQueryClient();
  const couponsQuery = useQuery({ queryKey: ["admin", "coupons"], queryFn: fetchCouponsAdmin });

  const [editing, setEditing] = useState<AdminCouponRow | null>(null);
  const [deleteConfirm, setDeleteConfirm] = useState<AdminCouponRow | null>(null);
  const [deleteError, setDeleteError] = useState("");
  const [toggleError, setToggleError] = useState("");

  const invalidate = () => queryClient.invalidateQueries({ queryKey: ["admin", "coupons"] });

  const toggleMutation = useMutation({
    mutationFn: (coupon: AdminCouponRow) =>
      updateCouponAdmin({
        couponId: coupon.couponId,
        status: coupon.status === "active" ? "inactive" : "active",
      }),
    onSuccess: () => {
      invalidate();
      setToggleError("");
    },
    onError: (err: Error) => setToggleError(err.message || "Failed to update coupon status."),
  });

  const deleteMutation = useMutation({
    mutationFn: (couponId: string) => deleteCouponAdmin(couponId),
    onSuccess: () => {
      invalidate();
      setDeleteConfirm(null);
      setDeleteError("");
    },
    onError: (err: Error) => setDeleteError(err.message || "Failed to delete coupon."),
  });

  const coupons = couponsQuery.data ?? [];

  return (
    <AdminPageShell>
      <AdminTableCard title="Coupons" titleHidden>
        {couponsQuery.isLoading ? (
          <RowsSkeleton label="Loading coupons" />
        ) : null}
        {couponsQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load coupons.</p>
        ) : null}
        {!couponsQuery.isLoading && !couponsQuery.isError && coupons.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No coupons yet. Create one below.</p>
        ) : null}

        {!couponsQuery.isLoading && !couponsQuery.isError && coupons.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[760px]">
              <caption className="sr-only">Coupon codes</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Code</th>
                  <th className="pb-2 pr-4 font-medium">Discount</th>
                  <th className="pb-2 pr-4 font-medium">Who can use it</th>
                  <th className="pb-2 pr-4 font-medium">Min order</th>
                  <th className="pb-2 pr-4 font-medium">Usage</th>
                  <th className="pb-2 pr-4 font-medium">Uses per customer</th>
                  <th className="pb-2 pr-4 font-medium">Status</th>
                  <th className="pb-2 pr-4 font-medium">Window</th>
                  <th className="pb-2 font-medium">Actions</th>
                </tr>
              </thead>
              <tbody>
                {coupons.map((coupon) => (
                  <CouponRow
                    key={coupon.couponId}
                    coupon={coupon}
                    isToggling={toggleMutation.isPending}
                    onEdit={() => setEditing(coupon)}
                    onToggleStatus={() => toggleMutation.mutate(coupon)}
                    onRequestDelete={() => {
                      setDeleteError("");
                      setDeleteConfirm(coupon);
                    }}
                  />
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
        {toggleError && (
          <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
            {toggleError}
          </p>
        )}
      </AdminTableCard>

      <CouponCreateForm />

      <CouponEditDialog coupon={editing} onClose={() => setEditing(null)} />

      <DeleteEntityDialog
        entity={deleteConfirm ? { name: deleteConfirm.code } : null}
        label="coupon"
        isPending={deleteMutation.isPending}
        error={deleteError}
        warning="This cannot be undone. Coupons with existing redemptions can't be deleted. Deactivate instead."
        onClose={() => {
          setDeleteConfirm(null);
          setDeleteError("");
        }}
        onConfirm={() => {
          if (deleteConfirm) deleteMutation.mutate(deleteConfirm.couponId);
        }}
      />
    </AdminPageShell>
  );
}
