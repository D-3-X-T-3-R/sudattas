"use client";

import { validatedRupeesToPaise } from "@/lib/admin-form-validation";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard, AdminField } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { DeleteEntityDialog } from "@/components/admin/delete-entity-dialog";
import { TransactionRow } from "@/domains/admin/transactions/components/transaction-row";
import {
  createTransactionAdmin,
  deleteTransactionAdmin,
  fetchTransactions,
  updateTransactionAdmin,
  type TransactionRow as TransactionRowData,
} from "@/lib/admin-transactions";
import { paiseToRupeesInput } from "@/lib/money";

export default function AdminTransactionsPage() {
  const queryClient = useQueryClient();
  const txQuery = useQuery({ queryKey: ["admin", "transactions"], queryFn: fetchTransactions });

  const [newUserId, setNewUserId] = useState("");
  /** Rupees, as typed — converted to paise only at the mutation call. */
  const [newAmountRupees, setNewAmountRupees] = useState("");
  const [newType, setNewType] = useState("");
  const [createError, setCreateError] = useState("");

  const [editingId, setEditingId] = useState<string | null>(null);
  const [editState, setEditState] = useState({ userId: "", amountRupees: "", type: "" });
  const [rowError, setRowError] = useState("");

  const [deleteConfirm, setDeleteConfirm] = useState<TransactionRowData | null>(null);
  const [deleteError, setDeleteError] = useState("");

  const invalidate = () => queryClient.invalidateQueries({ queryKey: ["admin", "transactions"] });

  const createMutation = useMutation({
    mutationFn: () =>
      createTransactionAdmin({
        userId: newUserId.trim(),
        amountPaise: String(validatedRupeesToPaise(newAmountRupees)),
        type: newType.trim(),
      }),
    onSuccess: () => {
      invalidate();
      setNewUserId("");
      setNewAmountRupees("");
      setNewType("");
      setCreateError("");
    },
    onError: (err: Error) => setCreateError(err.message || "Failed to record transaction."),
  });

  const updateMutation = useMutation({
    mutationFn: (transactionId: string) =>
      updateTransactionAdmin({
        transactionId,
        userId: editState.userId.trim(),
        amountPaise: String(validatedRupeesToPaise(editState.amountRupees)),
        type: editState.type.trim(),
      }),
    onSuccess: () => {
      invalidate();
      setEditingId(null);
      setRowError("");
    },
    onError: (err: Error) => setRowError(err.message || "Failed to update transaction."),
  });

  const deleteMutation = useMutation({
    mutationFn: (transactionId: string) => deleteTransactionAdmin(transactionId),
    onSuccess: () => {
      invalidate();
      setDeleteConfirm(null);
      setDeleteError("");
    },
    onError: (err: Error) => setDeleteError(err.message || "Failed to delete transaction."),
  });

  const transactions = txQuery.data ?? [];

  return (
    <AdminPageShell>
      <AdminTableCard title="Transactions" titleHidden>
        {txQuery.isLoading ? (
          <RowsSkeleton label="Loading transactions" />
        ) : null}
        {txQuery.isError ? (
          <p data-error="true" className="py-8 text-center text-sm text-[var(--color-error)]">Could not load transactions.</p>
        ) : null}
        {!txQuery.isLoading && !txQuery.isError && transactions.length === 0 ? (
          <p className="py-8 text-center text-sm text-[var(--color-muted)]">No transactions recorded yet.</p>
        ) : null}

        {!txQuery.isLoading && !txQuery.isError && transactions.length > 0 ? (
          <div className="relative overflow-x-auto">
            <table className="admin-table w-full border-collapse text-sm md:min-w-[640px]">
              <caption className="sr-only">Transaction ledger</caption>
              <thead>
                <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                  <th className="pb-2 pr-4 font-medium">Date</th>
                  <th className="pb-2 pr-4 font-medium">User</th>
                  <th className="pb-2 pr-4 font-medium">Amount</th>
                  <th className="pb-2 pr-4 font-medium">Type</th>
                  <th className="pb-2 font-medium">
                    <span className="sr-only">Actions</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {transactions.map((tx) => (
                  <TransactionRow
                    key={tx.transactionId}
                    tx={tx}
                    isEditing={editingId === tx.transactionId}
                    editState={editState}
                    setEditState={setEditState}
                    isSaving={updateMutation.isPending}
                    onBeginEdit={() => {
                      setEditingId(tx.transactionId);
                      setEditState({
                        userId: tx.userId,
                        amountRupees: paiseToRupeesInput(tx.amountPaise),
                        type: tx.type,
                      });
                      setRowError("");
                    }}
                    onSave={() => updateMutation.mutate(tx.transactionId)}
                    onCancel={() => {
                      setEditingId(null);
                      setRowError("");
                    }}
                    onRequestDelete={() => {
                      setDeleteError("");
                      setDeleteConfirm(tx);
                    }}
                  />
                ))}
              </tbody>
            </table>
          </div>
        ) : null}
        {rowError && (
          <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
            {rowError}
          </p>
        )}

        <div className="mt-4 border-t border-[var(--color-line)] pt-4">
          <p className="mb-3 text-sm font-semibold text-[var(--color-ink)]">Record a transaction</p>
          <div className="grid gap-3 sm:flex sm:flex-wrap sm:items-end">
            <AdminField label="User ID" className="sm:w-32">
              <Input
                value={newUserId}
                onChange={(e) => setNewUserId(e.target.value)}
                placeholder="e.g. 42"
              />
            </AdminField>
            <AdminField label="Amount (₹)" className="sm:w-36">
              <Input
                value={newAmountRupees}
                onChange={(e) => setNewAmountRupees(e.target.value)}
                placeholder="e.g. 499"
              />
            </AdminField>
            <AdminField label="Type" className="sm:w-56">
              <Input
                value={newType}
                onChange={(e) => setNewType(e.target.value)}
                placeholder="e.g. payment, refund"
              />
            </AdminField>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={!newUserId.trim() || !newAmountRupees.trim() || !newType.trim() || createMutation.isPending}
              onClick={() => createMutation.mutate()}
            >
              {createMutation.isPending ? "Recording…" : "Record"}
            </Button>
          </div>
          {createError && (
            <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
              {createError}
            </p>
          )}
        </div>
      </AdminTableCard>

      <DeleteEntityDialog
        entity={deleteConfirm ? { name: `transaction #${deleteConfirm.transactionId}` } : null}
        label="transaction"
        isPending={deleteMutation.isPending}
        error={deleteError}
        onClose={() => {
          setDeleteConfirm(null);
          setDeleteError("");
        }}
        onConfirm={() => {
          if (deleteConfirm) deleteMutation.mutate(deleteConfirm.transactionId);
        }}
      />
    </AdminPageShell>
  );
}
