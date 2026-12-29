"use client";

import Link from "next/link";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Download } from "lucide-react";
import { DATE_PRESETS, type DatePreset } from "@/domains/admin/orders/types";
import { formatOrderStatusName } from "@/domains/admin/orders/utils";
import { AdminFilterCard } from "@/components/admin/admin-cards";
import { NativeSelect } from "@/components/ui/native-select";

type OrdersFiltersCardProps = {
  datePreset: DatePreset;
  setDatePreset: (value: DatePreset) => void;
  statusId: string;
  setStatusId: (value: string) => void;
  pageSize: number;
  setPageSize: (value: number) => void;
  setPage: (value: number) => void;
  statuses: { statusId: string; statusName: string }[];
  userIdFromUrl?: string;
  onRefresh: () => void;
  onExportCsv: () => void;
  exportDisabled: boolean;
};

export function OrdersFiltersCard({
  datePreset: appliedDatePreset,
  setDatePreset: applyDatePreset,
  statusId: appliedStatusId,
  setStatusId: applyStatusId,
  pageSize: appliedPageSize,
  setPageSize: applyPageSize,
  setPage,
  statuses,
  userIdFromUrl,
  onRefresh,
  onExportCsv,
  exportDisabled,
}: OrdersFiltersCardProps) {
  const [datePreset, setDatePreset] = useState(appliedDatePreset);
  const [statusId, setStatusId] = useState(appliedStatusId);
  const [pageSize, setPageSize] = useState(appliedPageSize);
  return (
    <AdminFilterCard onOpen={() => { setDatePreset(appliedDatePreset); setStatusId(appliedStatusId); setPageSize(appliedPageSize); }}
      onApply={() => { setPage(1); applyDatePreset(datePreset); applyStatusId(statusId); applyPageSize(pageSize); }}
      onReset={() => { setDatePreset("30"); setStatusId(""); setPageSize(50); }}
      actions={<>
        <Button type="button" variant="outline" onClick={onRefresh}>Refresh</Button>
        <Button type="button" variant="outline" onClick={onExportCsv} disabled={exportDisabled}><Download className="h-4 w-4" />Export CSV</Button>
      </>}>
      <div className="flex flex-wrap items-end gap-5">
        <div>
          <p className="mb-1.5 text-sm font-medium text-[var(--color-muted)]">Date range</p>
          <div className="flex flex-wrap gap-2">
            {DATE_PRESETS.map(({ key, label }) => (
              <Button
                key={key}
                type="button"
                variant={datePreset === key ? "default" : "outline"}
                onClick={() => {
                  setDatePreset(key);
                }}
              >
                {label}
              </Button>
            ))}
          </div>
        </div>

        {userIdFromUrl ? (
          <div className="flex items-center gap-2 rounded-lg border border-[var(--color-line)] bg-[var(--color-surface-soft)] px-4 py-2.5 text-sm">
            <span className="text-[var(--color-muted)]">Customer:</span>
            <span className="text-[var(--color-ink)]">{userIdFromUrl}</span>
            <Link href="/imtheboss/orders" className="text-[var(--color-green)] hover:underline">
              Clear
            </Link>
          </div>
        ) : null}

        <div>
          <label htmlFor="orders-status" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Status
          </label>
          <NativeSelect
            id="orders-status"
            className="w-auto min-w-[11rem]"
            value={statusId}
            onChange={(e) => {
              setStatusId(e.target.value);
            }}
          >
            <option value="">All statuses</option>
            {statuses.map((s) => (
              <option key={s.statusId} value={s.statusId}>
                {formatOrderStatusName(s.statusName)}
              </option>
            ))}
          </NativeSelect>
        </div>

        <div>
          <label htmlFor="orders-page-size" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Per page
          </label>
          <NativeSelect
            id="orders-page-size"
            className="w-auto min-w-[6.5rem]"
            value={String(pageSize)}
            onChange={(e) => {
              setPageSize(Number(e.target.value));
            }}
          >
            <option value="20">20</option>
            <option value="50">50</option>
            <option value="100">100</option>
          </NativeSelect>
        </div>

      </div>
    </AdminFilterCard>
  );
}
