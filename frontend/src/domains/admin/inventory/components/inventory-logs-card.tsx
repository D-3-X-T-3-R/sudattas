"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminNumber } from "@/components/admin/admin-number";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { AdminTableCard, AdminField } from "@/components/admin/admin-cards";
import { createInventoryLog, deleteInventoryLog, type InventoryLogRow } from "@/lib/admin-queries";
import type { VariantLabelMap } from "@/domains/admin/inventory/types";
import { NativeSelect } from "@/components/ui/native-select";

function formatLogTime(raw: string): string {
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

interface InventoryLogsCardProps {
  logs: InventoryLogRow[];
  isLoading: boolean;
  isError: boolean;
  variantLabels: VariantLabelMap;
}

export function InventoryLogsCard({ logs, isLoading, isError, variantLabels }: InventoryLogsCardProps) {
  const queryClient = useQueryClient();
  const [variantId, setVariantId] = useState("");
  const [changeQuantity, setChangeQuantity] = useState("");
  const [reason, setReason] = useState("");
  const [formError, setFormError] = useState("");

  const invalidate = () => queryClient.invalidateQueries({ queryKey: ["admin", "inventory-logs"] });

  const createMutation = useMutation({
    mutationFn: () => createInventoryLog({ variantId, changeQuantity, reason: reason.trim() }),
    onSuccess: () => {
      invalidate();
      setVariantId("");
      setChangeQuantity("");
      setReason("");
      setFormError("");
    },
    onError: (err: Error) => setFormError(err.message || "Failed to add log entry."),
  });

  const deleteMutation = useMutation({
    mutationFn: (logId: string) => deleteInventoryLog(logId),
    onSuccess: () => invalidate(),
  });

  const variantOptions = Array.from(variantLabels.entries());

  return (
    <AdminTableCard title="Inventory logs">
      <p className="mb-3 text-sm text-[var(--color-muted)]">
        A manual audit trail of stock changes. Nothing in the system writes here automatically
        yet (orders, cancellations, and restocks don&apos;t log here), so this stays empty unless
        entries are added below.
      </p>

      {isLoading ? (
        <RowsSkeleton label="Loading" />
      ) : null}
      {isError ? (
        <p data-error="true" className="py-6 text-center text-sm text-[var(--color-error)]">Could not load inventory logs.</p>
      ) : null}

      {!isLoading && !isError && logs.length === 0 ? (
        <p className="py-6 text-center text-sm text-[var(--color-muted)]">No log entries yet.</p>
      ) : null}

      {!isLoading && !isError && logs.length > 0 ? (
        <div className="overflow-x-auto">
          <table className="admin-table w-full border-collapse text-sm md:min-w-[560px]">
            <caption className="sr-only">Inventory change log</caption>
            <thead>
              <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                <th className="pb-2 pr-4 font-medium">When</th>
                <th className="pb-2 pr-4 font-medium">Variant</th>
                <th className="pb-2 pr-4 font-medium">Change</th>
                <th className="pb-2 pr-4 font-medium">Reason</th>
                <th className="pb-2 font-medium sr-only">Actions</th>
              </tr>
            </thead>
            <tbody>
              {logs.map((log) => {
                const label = variantLabels.get(log.variantId);
                return (
                  <tr key={log.logId} className="border-b border-[var(--color-line)] last:border-0">
                    <td data-label="When" className="py-3 pr-4 text-[var(--color-muted)]">{formatLogTime(log.logTime)}</td>
                    <td data-label="Variant" className="py-3 pr-4 text-[var(--color-ink)]">
                      {label ? `${label.productName} (${label.sizeName})` : `Variant #${log.variantId}`}
                    </td>
                    <td data-label="Change" className="py-3 pr-4 text-[var(--color-ink)]"><AdminNumber value={log.changeQuantity} /></td>
                    <td data-label="Reason" className="py-3 pr-4 text-[var(--color-muted)]">{log.reason}</td>
                    <td data-actions className="py-3 text-right">
                      <Button
                        type="button"
                        onClick={() => deleteMutation.mutate(log.logId)}
                        disabled={deleteMutation.isPending}
                        aria-label="Delete log entry"
                        variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                      >
                        <Trash2 className="h-4 w-4" />
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : null}

      <div className="mt-4 border-t border-[var(--color-line)] pt-4">
        <p className="mb-3 text-sm font-semibold text-[var(--color-ink)]">Add a manual entry</p>
        <div className="grid gap-3 sm:flex sm:flex-wrap sm:items-end">
          <AdminField label="Product and size" className="sm:w-64">
            <NativeSelect
              value={variantId}
              onChange={(e) => setVariantId(e.target.value)}
            >
              <option value="">Select variant…</option>
              {variantOptions.map(([id, label]) => (
                <option key={id} value={id}>
                  {label.productName} ({label.sizeName})
                </option>
              ))}
            </NativeSelect>
          </AdminField>
          <AdminField label="Change" className="sm:w-32">
            <Input
              value={changeQuantity}
              onChange={(e) => setChangeQuantity(e.target.value)}
              placeholder="e.g. -2 or 10"
            />
          </AdminField>
          <AdminField label="Reason" className="sm:w-56">
            <Input
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              placeholder="e.g. Manual recount"
            />
          </AdminField>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!variantId || !changeQuantity.trim() || !reason.trim() || createMutation.isPending}
            onClick={() => createMutation.mutate()}
          >
            {createMutation.isPending ? "Adding…" : "Add entry"}
          </Button>
        </div>
        {formError && (
          <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
            {formError}
          </p>
        )}
      </div>
    </AdminTableCard>
  );
}
