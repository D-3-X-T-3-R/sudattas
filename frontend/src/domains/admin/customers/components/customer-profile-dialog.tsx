"use client";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useState } from "react";
import Link from "next/link";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { PhoneNumberInput } from "@/components/phone-number-input";
import { Input } from "@/components/ui/input";
import {
  fetchCustomerPiiExport,
  setCustomerStatus,
  updateCustomerAdmin,
  type CustomerListRow,
} from "@/lib/admin-queries";
import { Download, ExternalLink, Pencil, ShieldOff, ShieldCheck, User } from "lucide-react";
import { formatCreateDate } from "@/domains/admin/customers/utils";

/** "active" | never-set both render as nothing extra — only a non-active status is called out. */
function CustomerStatusBadge({ status }: { status: string | null }) {
  const key = (status ?? "").trim().toLowerCase();
  if (key !== "inactive" && key !== "suspended") return null;
  return (
    <span className="mt-1 inline-flex w-fit items-center rounded-full border border-[var(--color-error)] bg-[var(--color-error)]/10 px-2.5 py-0.5 text-xs font-medium capitalize text-[var(--color-error)]">
      {key}
    </span>
  );
}

type CustomerProfileDialogProps = {
  selectedCustomer: CustomerListRow | null;
  setSelectedCustomer: (value: CustomerListRow | null) => void;
  orderStats: Map<string, { count: number; totalPaise: number }>;
};

export function CustomerProfileDialog({
  selectedCustomer,
  setSelectedCustomer,
  orderStats,
}: CustomerProfileDialogProps) {
  if (!selectedCustomer) return null;

  return (
    <Dialog open={!!selectedCustomer} onOpenChange={(open) => !open && setSelectedCustomer(null)}>
      <DialogContent title="Customer profile" className="sm:max-w-md">
        {/* Keyed on userId so switching customers (or reopening after Save) resets the local
         * edit-mode/draft state via remount, instead of syncing it back from props in an effect. */}
        <CustomerProfileDialogBody
          key={selectedCustomer.userId}
          customer={selectedCustomer}
          orderStats={orderStats}
          onUpdated={setSelectedCustomer}
          onClose={() => setSelectedCustomer(null)}
        />
      </DialogContent>
    </Dialog>
  );
}

function useCustomerProfile(
  customer: CustomerListRow,
  onUpdated: (updated: CustomerListRow) => void
) {
  const queryClient = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [fullName, setFullName] = useState(customer.fullName ?? "");
  const [address, setAddress] = useState(customer.address ?? "");
  const [phone, setPhone] = useState(customer.phone ?? "");
  const [error, setError] = useState("");
  const [statusConfirmOpen, setStatusConfirmOpen] = useState(false);
  const [statusError, setStatusError] = useState("");
  const [piiError, setPiiError] = useState("");

  const isDeactivated = ["inactive", "suspended"].includes(
    (customer.userStatus ?? "").trim().toLowerCase()
  );

  const updateMutation = useMutation({
    mutationFn: () => updateCustomerAdmin({ userId: customer.userId, fullName, address, phone }),
    onSuccess: (updated) => {
      queryClient.invalidateQueries({ queryKey: ["admin", "customers"] });
      if (updated) onUpdated(updated);
      setEditing(false);
      setError("");
    },
    onError: (err: Error) => setError(err.message || "Failed to save changes."),
  });

  const statusMutation = useMutation({
    mutationFn: () =>
      setCustomerStatus(customer.userId, isDeactivated ? "active" : "inactive"),
    onSuccess: (updated) => {
      queryClient.invalidateQueries({ queryKey: ["admin", "customers"] });
      if (updated) onUpdated(updated);
      setStatusConfirmOpen(false);
      setStatusError("");
    },
    onError: (err: Error) => setStatusError(err.message || "Failed to update account status."),
  });

  const exportPiiMutation = useMutation({
    mutationFn: () => fetchCustomerPiiExport(customer.userId),
    onSuccess: (record) => {
      if (!record) {
        setPiiError("No PII record found for this customer.");
        return;
      }
      setPiiError("");
      const blob = new Blob([JSON.stringify(record, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `sudattas-customer-${customer.userId}-pii-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
    },
    onError: (err: Error) => setPiiError(err.message || "Failed to export PII."),
  });

  return {
    editing, setEditing, fullName, setFullName, address, setAddress, phone, setPhone,
    error, statusConfirmOpen, setStatusConfirmOpen, statusError, setStatusError,
    piiError, isDeactivated, updateMutation, statusMutation, exportPiiMutation,
  };
}

function CustomerStatusConfirmation({
  customer,
  profile,
}: {
  customer: CustomerListRow;
  profile: ReturnType<typeof useCustomerProfile>;
}) {
  const { statusConfirmOpen, setStatusConfirmOpen, statusError, isDeactivated, statusMutation } =
    profile;
  return (
    <Dialog
      open={statusConfirmOpen}
      onOpenChange={(open) => !open && !statusMutation.isPending && setStatusConfirmOpen(false)}
    >
      <DialogContent className="sm:max-w-md">
        <p className="text-sm leading-relaxed text-[var(--color-ink)]">
          {isDeactivated ? (
            <>
              Reactivate <strong>{customer.fullName ?? customer.username ?? customer.email}</strong>?
              They&rsquo;ll be able to log in and use their account again immediately.
            </>
          ) : (
            <>
              Deactivate <strong>{customer.fullName ?? customer.username ?? customer.email}</strong>?
              They won&rsquo;t be able to log in, check out, or take any account action until
              reactivated. Existing orders are unaffected. Changes may take up to a few
              minutes to take effect everywhere.
            </>
          )}
        </p>
        {statusError && (
          <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
            {statusError}
          </p>
        )}
        <div className="mt-5 flex justify-end gap-2">
          <Button
            variant="outline"
            onClick={() => setStatusConfirmOpen(false)}
            disabled={statusMutation.isPending}
          >
            Cancel
          </Button>
          <Button data-destructive={!isDeactivated}
            variant="outline"
            className={
              isDeactivated
                ? "border-[var(--color-green)]/30 text-[var(--color-green)] hover:bg-[var(--color-green)]/10"
                : "border-[var(--color-error)] text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
            }
            onClick={() => statusMutation.mutate()}
            disabled={statusMutation.isPending}
          >
            {statusMutation.isPending
              ? "Saving…"
              : isDeactivated
                ? "Reactivate"
                : "Deactivate"}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function CustomerProfileDialogBody({
  customer,
  orderStats,
  onUpdated,
  onClose,
}: {
  customer: CustomerListRow;
  orderStats: Map<string, { count: number; totalPaise: number }>;
  onUpdated: (updated: CustomerListRow) => void;
  onClose: () => void;
}) {
  const profile = useCustomerProfile(customer, onUpdated);
  const {
    editing, setEditing, fullName, setFullName, address, setAddress, phone, setPhone,
    error, setStatusConfirmOpen, setStatusError, piiError, isDeactivated,
    updateMutation, exportPiiMutation,
  } = profile;

  return (
    <div className="space-y-4 text-sm">
      <div className="flex items-center gap-3 border-b border-[var(--color-line)] pb-4">
        <div className="flex h-14 w-14 items-center justify-center rounded-full bg-[var(--color-line)]/40">
          <User className="h-7 w-7 text-[var(--color-muted)]" />
        </div>
        <div>
          <p className="text-lg font-semibold text-[var(--color-ink)]">
            {customer.fullName ?? customer.username ?? "-"}
          </p>
          <p className="text-[var(--color-muted)]">{customer.email}</p>
          <CustomerStatusBadge status={customer.userStatus} />
        </div>
      </div>
      <div className="flex gap-4 rounded-[var(--radius-panel)] bg-[var(--color-surface)] p-4">
        <div>
          <p className="text-sm text-[var(--color-muted)]">Orders</p>
          <p className="text-xl font-semibold text-[var(--color-ink)]">
            <AdminNumber value={orderStats.get(customer.userId)?.count ?? 0} />
          </p>
        </div>
        <div>
          <p className="text-sm text-[var(--color-muted)]">Total spent</p>
          <p className="text-xl font-semibold text-[var(--color-ink)]">
            {orderStats.get(customer.userId)
              ? <AdminAmount paise={orderStats.get(customer.userId)?.totalPaise} />
              : "-"}
          </p>
        </div>
      </div>

      {editing ? (
        <div className="space-y-2.5">
          <label className="block text-sm text-[var(--color-muted)]">
            Full name
            <Input
              value={fullName}
              onChange={(e) => setFullName(e.target.value)}
              className="mt-1"
            />
          </label>
          <label className="block text-sm text-[var(--color-muted)]">
            Address
            <Input
              value={address}
              onChange={(e) => setAddress(e.target.value)}
              className="mt-1"
            />
          </label>
          <label className="block text-sm text-[var(--color-muted)]">
            Phone
            <PhoneNumberInput
              id="admin-customer-phone" required={false}
              value={phone}
              onChange={(e) => setPhone(e.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20))}
              className="mt-1"
            />
          </label>
          {error && (
            <p data-error="true" className="text-sm text-[var(--color-error)]" role="alert">
              {error}
            </p>
          )}
          <div className="flex gap-2 pt-1">
            <Button
              type="button"
              size="sm"
              disabled={updateMutation.isPending}
              onClick={() => updateMutation.mutate()}
            >
              {updateMutation.isPending ? "Saving…" : "Save changes"}
            </Button>
            <Button type="button" variant="outline" size="sm" onClick={() => setEditing(false)}>
              Cancel
            </Button>
          </div>
        </div>
      ) : (
        <dl className="grid gap-2.5">
          <div>
            <dt className="text-sm text-[var(--color-muted)]">Signed in with</dt>
            <dd className="capitalize text-[var(--color-ink)]">{customer.authProvider}</dd>
          </div>
          <div>
            <dt className="text-sm text-[var(--color-muted)]">Customer since</dt>
            <dd className="text-[var(--color-ink)]">{formatCreateDate(customer.createDate)}</dd>
          </div>
          {customer.address && (
            <div>
              <dt className="text-sm text-[var(--color-muted)]">Address</dt>
              <dd className="text-[var(--color-ink)]">{customer.address}</dd>
            </div>
          )}
          {customer.phone && (
            <div>
              <dt className="text-sm text-[var(--color-muted)]">Phone</dt>
              <dd className="text-[var(--color-ink)]">{customer.phone}</dd>
            </div>
          )}
          <div>
            <dt className="text-sm text-[var(--color-muted)]">Customer ID</dt>
            <dd className="text-[var(--color-muted)]">{customer.userId}</dd>
          </div>
        </dl>
      )}

      {!editing && piiError && (
        <p data-error="true" className="text-sm text-[var(--color-error)]" role="alert">
          {piiError}
        </p>
      )}

      {!editing && (
        <div className="flex flex-wrap gap-2 pt-2">
          <Button asChild className="flex-1">
            <Link href={`/imtheboss/orders?userId=${encodeURIComponent(customer.userId)}`}>
              <ExternalLink className="mr-1.5 h-4 w-4" />
              View orders
            </Link>
          </Button>
          <Button type="button" variant="outline" onClick={() => setEditing(true)}>
            <Pencil className="mr-1.5 h-4 w-4" />
            Edit
          </Button>
          <Button
            type="button"
            variant="outline"
            disabled={exportPiiMutation.isPending}
            onClick={() => exportPiiMutation.mutate()}
          >
            <Download className="mr-1.5 h-4 w-4" />
            {exportPiiMutation.isPending ? "Exporting…" : "Export PII"}
          </Button>
          <Button data-destructive={!isDeactivated}
            type="button"
            variant="outline"
            className={
              isDeactivated
                ? "border-[var(--color-green)]/30 text-[var(--color-green)] hover:bg-[var(--color-green)]/10"
                : "border-[var(--color-error)] text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
            }
            onClick={() => {
              setStatusError("");
              setStatusConfirmOpen(true);
            }}
          >
            {isDeactivated ? (
              <ShieldCheck className="mr-1.5 h-4 w-4" />
            ) : (
              <ShieldOff className="mr-1.5 h-4 w-4" />
            )}
            {isDeactivated ? "Reactivate" : "Deactivate"}
          </Button>
          <Button type="button" variant="outline" onClick={onClose}>
            Close
          </Button>
        </div>
      )}

      <CustomerStatusConfirmation customer={customer} profile={profile} />
    </div>
  );
}
