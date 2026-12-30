"use client";

import { RowsSkeleton } from "@/components/ui/skeleton";

import { AdminAmount, AdminNumber } from "@/components/admin/admin-number";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { fetchProductsList } from "@/lib/admin-queries";
import { MAX_MONEY_PAISE, RUPEES_INPUT_REGEX, paiseToRupeesInput, rupeesInputToPaise } from "@/lib/money";
import { NativeSelect } from "@/components/ui/native-select";

export interface OrderLineDraft {
  key: string;
  productName: string;
  variantId: string;
  sizeName: string;
  quantity: string;
  unitPricePaise: string;
}

interface OrderCreateLineItemsProps {
  lines: OrderLineDraft[];
  onAdd: (line: OrderLineDraft) => void;
  onRemove: (key: string) => void;
}

export function OrderCreateLineItems({ lines, onAdd, onRemove }: OrderCreateLineItemsProps) {
  const [search, setSearch] = useState("");
  const [selectedProductId, setSelectedProductId] = useState("");
  const [selectedVariantId, setSelectedVariantId] = useState("");
  const [quantity, setQuantity] = useState("1");
  /** What the admin sees/types — rupees. Converted to paise only when the line is added. */
  const [unitPriceInput, setUnitPriceInput] = useState("");

  const searchQuery = useQuery({
    queryKey: ["admin", "order-create-product-search", search],
    queryFn: () => fetchProductsList({ name: search.trim() || undefined, limit: "20" }),
    enabled: search.trim().length > 0,
  });

  const selectedProduct = (searchQuery.data ?? []).find((p) => p.productId === selectedProductId);
  const variantOptions = selectedProduct?.variantStock ?? [];

  const subtotalPaise = lines.reduce(
    (sum, l) => sum + (Number(l.unitPricePaise) || 0) * (Number(l.quantity) || 0),
    0
  );

  const stock = variantOptions.find(variant => variant.variantId === selectedVariantId)?.quantity ?? 0;
  const canAdd = selectedVariantId && /^\d+$/.test(quantity) && Number.isSafeInteger(Number(quantity)) && Number(quantity) >= 1
    && Number(quantity) <= Math.min(999, stock) && RUPEES_INPUT_REGEX.test(unitPriceInput)
    && rupeesInputToPaise(unitPriceInput) > 0 && rupeesInputToPaise(unitPriceInput) * Number(quantity) <= MAX_MONEY_PAISE;

  return (
    <AdminTableCard title="Line items">
      <div className="space-y-3 rounded-lg border border-[var(--color-line)] p-3">
        <Input
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setSelectedProductId("");
            setSelectedVariantId("");
          }}
          aria-label="Search products"
          placeholder="Search products by name…"
         
        />

        {search.trim() && (
          <div className="max-h-40 overflow-y-auto rounded-lg border border-[var(--color-line)]">
            {searchQuery.isLoading ? (
              <RowsSkeleton label="Searching" rows={3} />
            ) : (searchQuery.data ?? []).length === 0 ? (
              <p className="p-2.5 text-sm text-[var(--color-muted)]">No matching products.</p>
            ) : (
              <ul>
                {(searchQuery.data ?? []).map((p) => (
                  <li key={p.productId}>
                    <button
                      type="button"
                      onClick={() => {
                        setSelectedProductId(p.productId);
                        setSelectedVariantId("");
                        setUnitPriceInput(paiseToRupeesInput(p.amountPaise));
                      }}
                      className={`w-full px-2.5 py-2 text-left text-sm hover:bg-[var(--color-surface-soft)] ${
                        selectedProductId === p.productId ? "bg-[var(--color-surface-soft)] font-medium" : ""
                      }`}
                    >
                      {p.name} <span className="text-[var(--color-muted)]">(<AdminAmount formatted={p.formatted} />)</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {selectedProduct && (
          <div className="flex flex-wrap items-end gap-2.5">
            <label className="text-sm text-[var(--color-muted)]">
              Size
              <NativeSelect
                value={selectedVariantId}
                onChange={(e) => setSelectedVariantId(e.target.value)}
                className="w-auto mt-1 block min-w-[10rem]"
              >
                <option value="">Select…</option>
                {variantOptions.map((v) => (
                  <option key={v.variantId} value={v.variantId} disabled={v.quantity <= 0}>
                    {v.sizeName || "Free Size"} {v.quantity <= 0 ? "(out of stock)" : `(${v.quantity} in stock)`}
                  </option>
                ))}
              </NativeSelect>
            </label>
            <label className="text-sm text-[var(--color-muted)]">
              Qty
              <Input
                type="number" min={1} max={Math.min(999, stock)} step={1} required inputMode="numeric"
                value={quantity}
                onChange={(e) => setQuantity(e.target.value)}
                className="mt-1 w-20"
              />
            </label>
            <label className="text-sm text-[var(--color-muted)]">
              Unit price (₹)
              <Input
                inputMode="decimal" required
                value={unitPriceInput}
                onChange={(e) => setUnitPriceInput(e.target.value)}
                className="mt-1 w-32"
              />
            </label>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={!canAdd}
              onClick={() => {
                if (!selectedProduct) return;
                const variant = variantOptions.find((v) => v.variantId === selectedVariantId);
                onAdd({
                  key: `${selectedVariantId}-${Date.now()}`,
                  productName: selectedProduct.name,
                  variantId: selectedVariantId,
                  sizeName: variant?.sizeName || "Free Size",
                  quantity,
                  unitPricePaise: String(rupeesInputToPaise(unitPriceInput)),
                });
                setSearch("");
                setSelectedProductId("");
                setSelectedVariantId("");
                setQuantity("1");
                setUnitPriceInput("");
              }}
            >
              Add line
            </Button>
          </div>
        )}
      </div>

      {lines.length > 0 ? (
        <div className="mt-4 overflow-x-auto">
          <table className="admin-table w-full border-collapse text-sm md:min-w-[560px]">
            <caption className="sr-only">Order line items</caption>
            <thead>
              <tr className="border-b border-[var(--color-line)] text-left text-sm text-[var(--color-muted)]">
                <th className="pb-2 pr-4 font-medium">Product</th>
                <th className="pb-2 pr-4 font-medium">Size</th>
                <th className="pb-2 pr-4 font-medium">Qty</th>
                <th className="pb-2 pr-4 font-medium">Unit price</th>
                <th className="pb-2 pr-4 font-medium">Line total</th>
                <th className="pb-2 font-medium sr-only">Actions</th>
              </tr>
            </thead>
            <tbody>
              {lines.map((l) => (
                <tr key={l.key} className="border-b border-[var(--color-line)] last:border-0">
                  <td data-label="Product" className="py-2.5 pr-4 text-[var(--color-ink)]">{l.productName}</td>
                  <td data-label="Size" className="py-2.5 pr-4 text-[var(--color-muted)]">{l.sizeName}</td>
                  <td data-label="Qty" className="py-2.5 pr-4 text-[var(--color-ink)]"><AdminNumber value={l.quantity} /></td>
                  <td data-label="Unit price" className="py-2.5 pr-4 text-[var(--color-ink)]">
                    <AdminAmount paise={Number(l.unitPricePaise) || 0} />
                  </td>
                  <td data-label="Line total" className="py-2.5 pr-4 text-[var(--color-ink)]">
                    <AdminAmount paise={(Number(l.unitPricePaise) || 0) * (Number(l.quantity) || 0)} />
                  </td>
                  <td data-actions className="py-2.5 text-right">
                    <Button
                      type="button"
                      onClick={() => onRemove(l.key)}
                      aria-label={`Remove ${l.productName} (${l.sizeName})`}
                      variant="ghost" size="icon" className="text-[var(--color-error)] hover:bg-[var(--color-error)]/10"
                    >
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="mt-3 text-right text-sm font-semibold text-[var(--color-ink)]">
            Subtotal: <AdminAmount paise={subtotalPaise} animateFromZero />
          </p>
        </div>
      ) : (
        <p className="mt-3 text-sm text-[var(--color-muted)]">No line items added yet.</p>
      )}
    </AdminTableCard>
  );
}
