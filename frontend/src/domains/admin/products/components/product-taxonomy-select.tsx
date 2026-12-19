"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { normalizeCatalogLabel } from "@/lib/catalog-labels";

interface ProductTaxonomySelectProps {
  field: "fabric" | "weave" | "occasion";
  value: string;
  options: string[];
  onChange: (value: string) => void;
  onAdd: (name: string) => Promise<string>;
}

export function ProductTaxonomySelect({ field, value, options, onChange, onAdd }: ProductTaxonomySelectProps) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const id = `admin-product-${field}`;
  const choices = [...new Set((value ? [...options, value] : options).map(normalizeCatalogLabel))];

  async function add() {
    if (!name.trim() || saving) return;
    setSaving(true);
    setError("");
    try {
      const existing = choices.find((choice) => choice.toLowerCase() === name.trim().toLowerCase());
      onChange(existing ?? await onAdd(normalizeCatalogLabel(name)));
      setOpen(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : `Could not add ${field}.`);
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="min-w-0">
      <label htmlFor={id} className="mb-1.5 block text-[15px] font-medium capitalize text-[var(--color-ink)]">{field}</label>
      <select id={id} name={field} value={normalizeCatalogLabel(value)} onChange={(event) => {
        if (event.target.value !== "__add__") {
          onChange(event.target.value);
          return;
        }
        setName("");
        setError("");
        setOpen(true);
      }} className="w-full rounded-lg border border-[var(--color-line)] bg-white px-4 py-3 text-[15px]">
        <option value="">Select {field}</option>
        {choices.map((choice) => <option key={choice} value={choice}>{choice}</option>)}
        <option value="__add__">+ Add {field}…</option>
      </select>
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
          {error && <p role="alert" className="mt-2 text-sm text-red-700">{error}</p>}
          <div className="mt-4 flex justify-end gap-2">
            <Button type="button" variant="outline" disabled={saving} onClick={() => setOpen(false)}>Cancel</Button>
            <Button type="button" disabled={saving || !name.trim()} onClick={() => void add()}>{saving ? "Adding…" : "Add"}</Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
