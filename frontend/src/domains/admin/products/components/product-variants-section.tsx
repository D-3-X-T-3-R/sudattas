"use client";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import type { ColorRow, SizeRow } from "@/lib/admin-queries";
import type { AdminProductVariantRow } from "@/lib/schemas";
import type { Dispatch, SetStateAction } from "react";
import { useState } from "react";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { categorySizeOptions } from "@/lib/category-variants";
import { findDuplicateVariantIndexes } from "../product-form-progress";
export { findDuplicateVariantIndexes } from "../product-form-progress";

type ProductVariantsSectionProps = {
  variants: AdminProductVariantRow[];
  setVariants: Dispatch<SetStateAction<AdminProductVariantRow[]>>;
  sizes: SizeRow[];
  colors: ColorRow[];
  categoryId: string;
  onAddColor: (name: string) => Promise<ColorRow>;
};

function AddColorDialog({ row, colors, onAddColor, onSelect, onClose }: {
  row: number | null;
  colors: ColorRow[];
  onAddColor: ProductVariantsSectionProps["onAddColor"];
  onSelect: (row: number, colorId: string) => void;
  onClose: () => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  async function add() {
    if (!name.trim() || row === null || saving) return;
    setSaving(true);
    setError("");
    try {
      const color = colors.find((c) => c.colorName.toLowerCase() === name.trim().toLowerCase())
        ?? await onAddColor(name.trim());
      onSelect(row, color.colorId);
      onClose();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Could not add color.");
    } finally {
      setSaving(false);
    }
  }
  return <Dialog open={row !== null} onOpenChange={(open) => { if (!open && !saving) onClose(); }}>
    <DialogContent title="Add color" className="max-w-sm">
      <label htmlFor="new-variant-color" className="mb-2 block text-sm font-medium">Color name</label>
      <Input id="new-variant-color" value={name} disabled={saving} onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); void add(); } }} />
      {error && <p data-error="true" role="alert" className="mt-2 text-sm text-[var(--color-error)]">{error}</p>}
      <div className="mt-4 flex flex-wrap justify-end gap-2">
        <Button type="button" variant="outline" disabled={saving} onClick={onClose}>Cancel</Button>
        <Button type="button" disabled={saving || !name.trim()} onClick={() => void add()}>{saving ? "Adding…" : "Add color"}</Button>
      </div>
    </DialogContent>
  </Dialog>;
}

export function ProductVariantsSection({
  variants,
  setVariants,
  sizes,
  colors,
  categoryId,
  onAddColor,
}: ProductVariantsSectionProps) {
  const duplicateIndexes = findDuplicateVariantIndexes(variants);
  const sizeOptions = categorySizeOptions(categoryId, sizes);
  const [colorRow, setColorRow] = useState<number | null>(null);
  return (
    <div className="mt-8 border-t border-[var(--color-line)] pt-5">
      <h3 className="text-[15px] font-semibold text-[var(--color-ink)]">
        Sizes &amp; colors *
      </h3>
      <p className="mt-1.5 text-sm text-[var(--color-muted)]">
        Add size/color combinations. Each one can have an extra price and starting stock.
      </p>
      <div className="mt-3 space-y-2.5">
        {variants.map((v, idx) => {
          const isDuplicate = duplicateIndexes.has(idx);
          return (
          <div
            key={idx}
            className={cn(
              "flex flex-wrap items-end gap-2.5 rounded-xl border bg-white/40 p-3.5",
              isDuplicate ? "border-[var(--color-error)] bg-[var(--color-error)]/10" : "border-[var(--color-line)]"
            )}
          >
            <select
              className={cn(
                "h-11 min-w-[7rem] rounded-lg border border-[var(--color-line)] bg-white px-3 text-[15px]",
                "focus:outline-none focus:ring-2 focus:ring-[var(--color-focus)]"
              )}
              value={v.sizeId}
              onChange={(e) => setVariants((prev) => prev.map((row, i) => i === idx ? { ...row, sizeId: e.target.value } : row))}
              aria-label={`Variant ${idx + 1} size`}
            >
              <option value="">Select size</option>
              {v.sizeId && !sizeOptions.some((s) => s.sizeId === v.sizeId) && (
                <option value={v.sizeId} disabled>{sizes.find((s) => s.sizeId === v.sizeId)?.sizeName ?? v.sizeId} (existing)</option>
              )}
              {sizeOptions.map((s) => (
                <option key={s.sizeId} value={s.sizeId}>
                  {s.sizeName}
                </option>
              ))}
            </select>
            <select
              className={cn(
                "h-11 min-w-[7rem] rounded-lg border border-[var(--color-line)] bg-white px-3 text-[15px]",
                "focus:outline-none focus:ring-2 focus:ring-[var(--color-focus)]"
              )}
              value={v.colorId}
              onChange={(e) => {
                if (e.target.value === "__add__") {
                  setColorRow(idx);
                  return;
                }
                setVariants((prev) => {
                  const next = [...prev];
                  next[idx] = { ...next[idx], colorId: e.target.value };
                  return next;
                });
              }}
              aria-label={`Variant ${idx + 1} color`}
            >
              <option value="">Select color</option>
              {colors.map((c) => (
                <option key={c.colorId} value={c.colorId}>
                  {c.colorName}
                </option>
              ))}
              <option value="__add__">+ Add color…</option>
            </select>
            <Input
              type="text"
              inputMode="decimal"
              placeholder="Extra price (₹)"
              value={v.additionalPricePaise}
              onChange={(e) =>
                setVariants((prev) => {
                  const next = [...prev];
                  next[idx] = { ...next[idx], additionalPricePaise: e.target.value };
                  return next;
                })
              }
              className="h-11 w-32 rounded-lg text-[15px]"
              aria-label={`Variant ${idx + 1} extra price in rupees`}
            />
            <Input
              type="text"
              inputMode="numeric"
              placeholder="QTY"
              value={v.quantityAvailable}
              onChange={(e) =>
                setVariants((prev) => {
                  const next = [...prev];
                  next[idx] = { ...next[idx], quantityAvailable: e.target.value };
                  return next;
                })
              }
              className="h-11 w-24 rounded-lg text-[15px]"
              aria-label={`Variant ${idx + 1} quantity`}
            />
            <Input
              type="text"
              placeholder="Reorder"
              value={v.reorderLevel}
              onChange={(e) =>
                setVariants((prev) => {
                  const next = [...prev];
                  next[idx] = { ...next[idx], reorderLevel: e.target.value };
                  return next;
                })
              }
              className="h-11 w-24 rounded-lg text-[15px]"
              aria-label={`Variant ${idx + 1} reorder level`}
            />
            <Button data-destructive={true}
              type="button"
              variant="outline"
              className="text-[var(--color-error)]"
              onClick={() => setVariants((prev) => prev.filter((_, i) => i !== idx))}
            >
              Remove
            </Button>
            {isDuplicate && (
              <p className="w-full text-sm text-[var(--color-error)]" role="alert">
                Duplicate size/color. This combination is already used by another row above. Remove one or change its size/color.
              </p>
            )}
          </div>
          );
        })}
        <Button
          type="button"
          data-add-variant
          variant="outline"
          className="rounded-lg border-[var(--color-line)]"
          onClick={() =>
            setVariants((prev) => [
              ...prev,
              {
                sizeId: "",
                colorId: "",
                additionalPricePaise: "",
                quantityAvailable: "",
                reorderLevel: "",
              },
            ])
          }
        >
          + Add variant
        </Button>
      </div>
      {colorRow !== null && <AddColorDialog row={colorRow} colors={colors} onAddColor={onAddColor}
        onClose={() => setColorRow(null)} onSelect={(idx, colorId) =>
          setVariants((prev) => prev.map((row, i) => i === idx ? { ...row, colorId } : row))} />}
    </div>
  );
}
