"use client";

import { Button } from "@/components/ui/button";
import { useState } from "react";
import { Input } from "@/components/ui/input";
import { Download } from "lucide-react";
import { AdminFilterCard } from "@/components/admin/admin-cards";
import { NativeSelect } from "@/components/ui/native-select";

type CustomersFiltersCardProps = {
  searchQuery: string;
  setSearchQuery: (value: string) => void;
  phoneQuery: string;
  setPhoneQuery: (value: string) => void;
  filterAuth: string;
  setFilterAuth: (value: string) => void;
  pageSize: number;
  setPageSize: (value: number) => void;
  setPage: (value: number) => void;
  onRefresh: () => void;
  onExportCsv: () => void;
  exportDisabled: boolean;
};

export function CustomersFiltersCard({
  searchQuery,
  setSearchQuery,
  phoneQuery,
  setPhoneQuery,
  filterAuth: appliedFilterAuth,
  setFilterAuth: applyFilterAuth,
  pageSize: appliedPageSize,
  setPageSize: applyPageSize,
  setPage,
  onRefresh,
  onExportCsv,
  exportDisabled,
}: CustomersFiltersCardProps) {
  const [filterAuth, setFilterAuth] = useState(appliedFilterAuth);
  const [pageSize, setPageSize] = useState(appliedPageSize);
  return (
    <AdminFilterCard onOpen={() => { setFilterAuth(appliedFilterAuth); setPageSize(appliedPageSize); }}
      onApply={() => { setPage(1); applyFilterAuth(filterAuth); applyPageSize(pageSize); }}
      onReset={() => { setFilterAuth(""); setPageSize(50); }}
      actions={<>
        <Button type="button" variant="outline" onClick={onRefresh}>Refresh</Button>
        <Button type="button" variant="outline" onClick={onExportCsv} disabled={exportDisabled}><Download className="h-4 w-4" />Export CSV</Button>
      </>}
      preview={<>
        <div>
          <label htmlFor="customers-search" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Search
          </label>
          <Input
            id="customers-search"
            type="text"
            placeholder="Name, email, phone, or ID"
            value={searchQuery}
            onChange={(e) => {
              setPage(1);
              setSearchQuery(e.target.value);
            }}
            className="h-11 w-full max-w-72 text-[15px] sm:w-72"
          />
        </div>

        <div>
          <label htmlFor="customers-phone-search" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Phone number
          </label>
          <Input id="customers-phone-search" type="tel" placeholder="Enter any digits" value={phoneQuery}
            onChange={(event) => { setPage(1); setPhoneQuery(event.target.value); }}
            className="h-11 w-full max-w-56 text-[15px] sm:w-56" />
        </div>

      </>}>
      <div className="flex flex-wrap items-end gap-4">
        <div>
          <label htmlFor="customers-auth" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Signed in with
          </label>
          <NativeSelect
            id="customers-auth"
            className="w-auto min-w-[9rem]"
            value={filterAuth}
            onChange={(e) => {
              setFilterAuth(e.target.value);
            }}
          >
            <option value="">All</option>
            <option value="email">Email</option>
            <option value="google">Google</option>
          </NativeSelect>
        </div>

        <div>
          <label htmlFor="customers-page-size" className="mb-1.5 block text-sm font-medium text-[var(--color-muted)]">
            Per page
          </label>
          <NativeSelect
            id="customers-page-size"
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
