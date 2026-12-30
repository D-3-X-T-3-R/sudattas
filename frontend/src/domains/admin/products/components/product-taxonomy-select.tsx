"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { normalizeCatalogLabel } from "@/lib/catalog-labels";
import { encodeOccasions, occasionValues, MAX_PRODUCT_OCCASIONS } from "@/lib/product-occasions";
import { NativeSelect } from "@/components/ui/native-select";

interface ProductTaxonomySelectProps {
  field: "fabric" | "weave" | "occasion";
  value: string;
  options: string[];
  onChange: (value: string) => void;
  onAdd: (name: string) => Promise<string>;
  multiple?: boolean;
}

export function ProductTaxonomySelect({ field, value, options, onChange, onAdd, multiple = false }: ProductTaxonomySelectProps) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const id = `admin-product-${field}`;
  const selected = multiple ? occasionValues(value) : value ? [normalizeCatalogLabel(value)] : [];
  const choices = [...new Set([...options, ...selected].map(normalizeCatalogLabel).filter(Boolean))];

  async function add() {
    if (!name.trim() || saving) return;
    setSaving(true);
    setError("");
    try {
      const existing = choices.find((choice) => choice.toLowerCase() === name.trim().toLowerCase());
      const added = existing ?? await onAdd(normalizeCatalogLabel(name));
      onChange(multiple ? encodeOccasions([...selected, added]) : added);
      setOpen(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : `Could not add ${field}.`);
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="min-w-0">
      {multiple ? <fieldset>
        <legend className="mb-1.5 block text-sm font-medium text-[var(--color-ink)]">Occasions</legend>
        <div className="grid max-h-56 grid-cols-1 gap-x-4 overflow-y-auto rounded-lg border border-[var(--color-line)] bg-white px-3 py-1 sm:grid-cols-2">
          {choices.length ? choices.map(choice => <label key={choice} className="flex min-h-11 cursor-pointer items-center gap-3 text-sm has-disabled:cursor-not-allowed">
            <Checkbox name={field} value={choice} checked={selected.includes(choice)} disabled={!selected.includes(choice) && selected.length >= MAX_PRODUCT_OCCASIONS}
              onChange={event => onChange(encodeOccasions(event.target.checked ? [...selected, choice] : selected.filter(item => item !== choice)))} />
            {choice}
          </label>) : <p className="text-sm text-[var(--color-muted)]">No occasions added yet.</p>}
        </div>
        <p className="mt-1.5 text-xs text-[var(--color-muted)]">Select all that apply (up to {MAX_PRODUCT_OCCASIONS}).</p>
        <Button type="button" size="sm" variant="outline" className="mt-2" disabled={selected.length >= MAX_PRODUCT_OCCASIONS} onClick={() => { setName(""); setError(""); setOpen(true); }}>+ Add occasion</Button>
      </fieldset> : <>
      <label htmlFor={id} className="mb-1.5 block text-sm font-medium capitalize text-[var(--color-ink)]">{field}</label>
      <NativeSelect id={id} name={field} value={normalizeCatalogLabel(value)} onChange={(event) => {
        if (event.target.value !== "__add__") {
          onChange(event.target.value);
          return;
        }
        setName("");
        setError("");
        setOpen(true);
      }}>
        <option value="">Select {field}</option>
        {choices.map((choice) => <option key={choice} value={choice}>{choice}</option>)}
        <option value="__add__">+ Add {field}…</option>
      </NativeSelect>
      </>}
      <Dialog open={open} onOpenChange={(next) => { if (!saving) setOpen(next); }}>
        <DialogContent title={`Add ${field}`} className="max-w-sm">
          <label htmlFor={`new-${field}`} className="mb-2 block text-sm font-medium">Name</label>
          <Input id={`new-${field}`} value={name} onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void add();
              }
            }} disabled={saving} />
          {error && <p data-error="true" role="alert" className="mt-2 text-sm text-[var(--color-error)]">{error}</p>}
          <div className="mt-4 flex justify-end gap-2">
            <Button type="button" variant="outline" disabled={saving} onClick={() => setOpen(false)}>Cancel</Button>
            <Button type="button" disabled={saving || !name.trim()} onClick={() => void add()}>{saving ? "Adding…" : "Add"}</Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
