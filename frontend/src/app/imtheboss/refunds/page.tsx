"use client";

import { validatedRupeesToPaise } from "@/lib/admin-form-validation";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useSession } from "next-auth/react";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard, AdminField } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { StatusBadge } from "@/components/admin/status-badge";
import {
  createRefundAdmin,
  fetchRefundAttemptsAdmin,
  fetchRefundsAdmin,
  resolveRefundAttemptNeedsReview,
} from "@/lib/admin-refunds";

function formatDate(raw: string): string {
  if (!raw) return "N/A";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw;
  return d.toLocaleDateString("en-IN", { day: "2-digit", month: "short", year: "numeric" });
}

function useRefundData() {
  const queryClient = useQueryClient();
  const { data: session } = useSession();
  const actorId = session?.user?.email ?? "admin";

  const [attemptRowError, setAttemptRowError] = useState<Record<string, string>>({});
  const [newOrderId, setNewOrderId] = useState("");
  const [newGatewayRefundId, setNewGatewayRefundId] = useState("");
  const [newAmountRupees, setNewAmountRupees] = useState("");
  const [createError, setCreateError] = useState("");

  const attemptsQuery = useQuery({
    queryKey: ["admin", "refund-attempts"],
    queryFn: () => fetchRefundAttemptsAdmin(),
  });
  const refundsQuery = useQuery({
    queryKey: ["admin", "refunds"],
    queryFn: fetchRefundsAdmin,
  });

  const invalidateAttempts = () =>
    queryClient.invalidateQueries({ queryKey: ["admin", "refund-attempts"] });
  const invalidateRefunds = () => queryClient.invalidateQueries({ queryKey: ["admin", "refunds"] });

  const setAttemptError = (attemptId: string, message: string) =>
    setAttemptRowError((prev) => ({ ...prev, [attemptId]: message }));

  const resolveMutation = useMutation({
    mutationFn: (params: { attemptId: string; resolution: "retry" | "mark_settled" }) =>
      resolveRefundAttemptNeedsReview({ ...params, actorId }),
    onSuccess: (_, { attemptId }) => {
      invalidateAttempts();
      setAttemptError(attemptId, "");
    },
    onError: (err: Error, { attemptId }) =>
      setAttemptError(attemptId, err.message || "Failed to resolve refund attempt."),
  });

  const createRefundMutation = useMutation({
    mutationFn: () =>
      createRefundAdmin({
        orderId: newOrderId.trim(),
        gatewayRefundId: newGatewayRefundId.trim(),
        amountPaise: String(validatedRupeesToPaise(newAmountRupees)),
      }),
    onSuccess: () => {
      invalidateRefunds();
      setNewOrderId("");
      setNewGatewayRefundId("");
      setNewAmountRupees("");
      setCreateError("");
    },
    onError: (err: Error) => setCreateError(err.message || "Failed to record refund."),
  });

  return {
    attemptRowError,
    newOrderId,
    setNewOrderId,
    newGatewayRefundId,
    setNewGatewayRefundId,
    newAmountRupees,
    setNewAmountRupees,
    createError,
    attemptsQuery,
    refundsQuery,
    resolveMutation,
    createRefundMutation,
  };
}

function RefundForm({ data }: { data: ReturnType<typeof useRefundData> }) {
  const {
    newOrderId,
    setNewOrderId,
    newGatewayRefundId,
    setNewGatewayRefundId,
    newAmountRupees,
    setNewAmountRupees,
    createError,
    createRefundMutation,
  } = data;
  return (
    <div className="mt-4 border-t border-[var(--color-line)] pt-4">
      <p className="mb-3 text-sm font-semibold text-[var(--color-ink)]">Record a refund</p>
      <div className="grid gap-3 sm:flex sm:flex-wrap sm:items-end">
        <AdminField label="Order ID" className="sm:w-32">
          <Input
            value={newOrderId}
            onChange={(e) => setNewOrderId(e.target.value)}
            placeholder="e.g. 120"
          />
        </AdminField>
        <AdminField label="Gateway refund ID" className="sm:w-56">
          <Input
            value={newGatewayRefundId}
            onChange={(e) => setNewGatewayRefundId(e.target.value)}
            placeholder="rfnd_..."
          />
        </AdminField>
        <AdminField label="Amount (₹)" className="sm:w-36">
          <Input
            value={newAmountRupees}
            onChange={(e) => setNewAmountRupees(e.target.value)}
            placeholder="e.g. 499"
          />
        </AdminField>
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={
            !newOrderId.trim() ||
            !newGatewayRefundId.trim() ||
            !newAmountRupees.trim() ||
            createRefundMutation.isPending
          }
          onClick={() => createRefundMutation.mutate()}
        >
          {createRefundMutation.isPending ? "Recording…" : "Record"}
        </Button>
      </div>
      {createError && (
        <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
          {createError}
        </p>
      )}
    </div>
  );
}

export default function AdminRefundsPage() {
  const data = useRefundData();
  const { attemptRowError, attemptsQuery, refundsQuery, resolveMutation } = data;

  const attempts = attemptsQuery.data ?? [];
  const refunds = refundsQuery.data ?? [];
  const needsReviewCount = attempts.filter((a) => a.status === "needs_review").length;

  return (
    <AdminPageShell>
      <AdminTableCard
        title="Refund attempts"
      >
        <p className="mb-3 text-sm text-[var(--color-muted)]">
          {needsReviewCount > 0
            ? <><AdminNumber value={needsReviewCount} /> attempt{needsReviewCount === 1 ? " needs" : "s need"} review.</>
            : "Automatic refund attempts against Razorpay payments. Most resolve on their own; only ones stuck in needs_review require action."}
        </p>
        {attemptsQuery.isLoading ? (
          <RowsSkeleton label="Loading refund attempts" />
        ) : null}
        {attemptsQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load refund attempts.</p>
        ) : null}
        {!attemptsQuery.isLoading && !attemptsQuery.isError && attempts.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No refund attempts recorded yet.</p>
        ) : null}

        {!attemptsQuery.isLoading && !attemptsQuery.isError && attempts.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[820px]">
              <caption className="sr-only">Refund attempts against gateway payments</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Attempt</th>
                  <th className="pb-2 pr-4 font-medium">Order</th>
                  <th className="pb-2 pr-4 font-medium">Amount sent</th>
                  <th className="pb-2 pr-4 font-medium">Status</th>
                  <th className="pb-2 pr-4 font-medium">Error</th>
                  <th className="pb-2 pr-4 font-medium">Updated</th>
                  <th className="pb-2 font-medium">Actions</th>
                </tr>
              </thead>
              <tbody>
                {attempts.map((a) => (
                  <tr key={a.attemptId} className="border-b border-[var(--color-line)] last:border-0 align-top">
                    <td data-label="Attempt" className="py-3 pr-4 text-[var(--color-ink)]">#{a.attemptId}</td>
                    <td data-label="Order" className="py-3 pr-4 text-[var(--color-muted)]">#{a.orderId}</td>
                    <td data-label="Amount sent" className="py-3 pr-4 text-[var(--color-ink)]">
                      <AdminAmount paise={a.amountSentToGatewayPaise} />
                    </td>
                    <td data-label="Status" className="py-3 pr-4">
                      <StatusBadge label={a.status} />
                    </td>
                    <td data-label="Error" className="max-w-[14rem] py-3 pr-4 text-sm">
                      {a.providerError ? <span className="text-[var(--color-error)]">{a.providerError}</span> : <span className="text-[var(--color-muted)]">None</span>}
                    </td>
                    <td data-label="Updated" className="py-3 pr-4 text-[var(--color-muted)]">{formatDate(a.updatedAt)}</td>
                    <td data-actions className="py-3">
                      {a.status === "needs_review" ? (
                        <div className="flex flex-col gap-1.5">
                          <div className="flex flex-wrap gap-1.5">
                            <Button
                              type="button"
                              size="sm"
                              variant="outline"
                              disabled={resolveMutation.isPending}
                              onClick={() =>
                                resolveMutation.mutate({ attemptId: a.attemptId, resolution: "retry" })
                              }
                            >
                              Retry
                            </Button>
                            <Button
                              type="button"
                              size="sm"
                              variant="outline"
                              disabled={resolveMutation.isPending}
                              onClick={() =>
                                resolveMutation.mutate({ attemptId: a.attemptId, resolution: "mark_settled" })
                              }
                            >
                              Mark settled
                            </Button>
                          </div>
                          {attemptRowError[a.attemptId] && (
                            <p className="text-xs text-[var(--color-error)]" role="alert">
                              {attemptRowError[a.attemptId]}
                            </p>
                          )}
                        </div>
                      ) : null}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
      </AdminTableCard>

      <AdminTableCard title="Refunds">
        <p className="mb-3 text-sm text-[var(--color-muted)]">
          A manually maintained record of settled refunds. Nothing writes here automatically for
          refunds processed outside this system; use it to log those for accounting.
        </p>
        {refundsQuery.isLoading ? (
          <RowsSkeleton label="Loading refunds" />
        ) : null}
        {refundsQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load refunds.</p>
        ) : null}
        {!refundsQuery.isLoading && !refundsQuery.isError && refunds.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No refunds recorded yet.</p>
        ) : null}

        {!refundsQuery.isLoading && !refundsQuery.isError && refunds.length > 0 ? (
          <div className="overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[640px]">
              <caption className="sr-only">Recorded refunds</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Order</th>
                  <th className="pb-2 pr-4 font-medium">Gateway refund ID</th>
                  <th className="pb-2 pr-4 font-medium">Amount</th>
                  <th className="pb-2 pr-4 font-medium">Status</th>
                  <th className="pb-2 font-medium">Date</th>
                </tr>
              </thead>
              <tbody>
                {refunds.map((r) => (
                  <tr key={r.refundId} className="border-b border-[var(--color-line)] last:border-0">
                    <td data-label="Order" className="py-3 pr-4 text-[var(--color-ink)]">#{r.orderId}</td>
                    <td data-label="Refund ID" className="py-3 pr-4 text-[var(--color-muted)]">{r.gatewayRefundId}</td>
                    <td data-label="Amount" className="py-3 pr-4 text-[var(--color-ink)]"><AdminAmount paise={r.amountPaise} /></td>
                    <td data-label="Status" className="py-3 pr-4">
                      <StatusBadge label={r.status} />
                    </td>
                    <td data-label="Date" className="py-3 text-[var(--color-muted)]">{formatDate(r.createdAt)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : null}

        <RefundForm data={data} />
      </AdminTableCard>
    </AdminPageShell>
  );
}
