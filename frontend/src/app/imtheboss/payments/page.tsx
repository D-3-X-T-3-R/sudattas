"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminAmount } from "@/components/admin/admin-number";
import { useState } from "react";
import { useDebouncedValue } from "@/hooks/use-debounced-value";
import { useQuery } from "@tanstack/react-query";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { StatusBadge } from "@/components/admin/status-badge";
import { searchPaymentIntentsAdmin } from "@/lib/admin-payment-intents";
import { NativeSelect } from "@/components/ui/native-select";

const STATUS_OPTIONS = [
  { value: "", label: "All statuses" },
  { value: "pending", label: "Pending" },
  { value: "processed", label: "Processed" },
  { value: "client_verified", label: "Client verified" },
  { value: "needs_review", label: "Needs review" },
  { value: "failed", label: "Failed" },
];

function formatDate(raw: string): string {
  if (!raw) return "N/A";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleString("en-IN", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export default function AdminPaymentsPage() {
  const [orderId, setOrderId] = useState("");
  const [razorpayPaymentId, setRazorpayPaymentId] = useState("");
  const [status, setStatus] = useState("");
  const debouncedOrderId = useDebouncedValue(orderId.trim());
  const debouncedPaymentId = useDebouncedValue(razorpayPaymentId.trim());
  const filters = {
    orderId: debouncedOrderId || undefined,
    razorpayPaymentId: debouncedPaymentId || undefined,
    status: status || undefined,
  };

  const paymentsQuery = useQuery({
    queryKey: ["admin", "payment-intents", filters],
    queryFn: () => searchPaymentIntentsAdmin(filters),
  });

  const handleClear = () => {
    setOrderId("");
    setRazorpayPaymentId("");
    setStatus("");
  };

  const payments = paymentsQuery.data ?? [];

  return (
    <AdminPageShell>
      <AdminTableCard
        title="Payment intents"
        titleHidden
      >
        <div className="mb-5 grid gap-3 sm:flex sm:flex-wrap sm:items-end">
          <div>
            <label htmlFor="admin-payments-order-id" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
              Order ID
            </label>
            <Input
              id="admin-payments-order-id"
              value={orderId}
              onChange={(e) => setOrderId(e.target.value)}
              placeholder="e.g. 120"
              className="sm:w-32"
            />
          </div>
          <div>
            <label htmlFor="admin-payments-razorpay-id" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
              Razorpay payment ID
            </label>
            <Input
              id="admin-payments-razorpay-id"
              value={razorpayPaymentId}
              onChange={(e) => setRazorpayPaymentId(e.target.value)}
              placeholder="pay_..."
              className="sm:w-48"
            />
          </div>
          <div>
            <label htmlFor="admin-payments-status" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
              Status
            </label>
            <NativeSelect
              id="admin-payments-status"
              value={status}
              onChange={(e) => setStatus(e.target.value)}
              className="sm:w-auto"
            >
              {STATUS_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </NativeSelect>
          </div>
          <Button type="button" size="sm" variant="outline" onClick={handleClear}>
            Clear
          </Button>
        </div>

        {paymentsQuery.isLoading ? (
          <RowsSkeleton label="Loading payment intents" />
        ) : null}
        {paymentsQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load payment intents.</p>
        ) : null}
        {!paymentsQuery.isLoading && !paymentsQuery.isError && payments.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No payment intents match these filters.</p>
        ) : null}

        {!paymentsQuery.isLoading && !paymentsQuery.isError && payments.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[900px]">
              <caption className="sr-only">Payment intents</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Intent</th>
                  <th className="pb-2 pr-4 font-medium">Order</th>
                  <th className="pb-2 pr-4 font-medium">Razorpay payment ID</th>
                  <th className="pb-2 pr-4 font-medium">Amount</th>
                  <th className="pb-2 pr-4 font-medium">Gateway fee/tax</th>
                  <th className="pb-2 pr-4 font-medium">Status</th>
                  <th className="pb-2 font-medium">Created</th>
                </tr>
              </thead>
              <tbody>
                {payments.map((p) => (
                  <tr key={p.intentId} className="border-b border-[var(--color-line)] last:border-0 align-top">
                    <td data-label="Intent" className="py-3 pr-4 text-[var(--color-ink)]">#{p.intentId}</td>
                    <td data-label="Order" className="py-3 pr-4 text-[var(--color-muted)]">{p.orderId ? `#${p.orderId}` : "N/A"}</td>
                    <td data-label="Payment ID" className="max-w-[14rem] truncate py-3 pr-4 text-xs text-[var(--color-muted)]" title={p.razorpayPaymentId ?? undefined}>
                      {p.razorpayPaymentId ?? "N/A"}
                    </td>
                    <td data-label="Amount" className="py-3 pr-4 text-[var(--color-ink)]"><AdminAmount paise={p.amountPaise} /></td>
                    <td data-label="Fee / tax" className="py-3 pr-4 text-xs text-[var(--color-muted)]">
                      {p.gatewayFeePaise || p.gatewayTaxPaise
                        ? <><AdminAmount paise={p.gatewayFeePaise ?? 0} /> / <AdminAmount paise={p.gatewayTaxPaise ?? 0} /></>
                        : "N/A"}
                    </td>
                    <td data-label="Status" className="py-3 pr-4">
                      <StatusBadge label={p.status} />
                    </td>
                    <td data-label="Created" className="py-3 text-[var(--color-muted)]">{formatDate(p.createdAt)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
      </AdminTableCard>
    </AdminPageShell>
  );
}
