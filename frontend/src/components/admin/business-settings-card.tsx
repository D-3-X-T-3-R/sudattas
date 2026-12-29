"use client";

import { useState, type FormEvent } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import { Settings } from "lucide-react";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { FormSkeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { fetchBusinessSettings, updateBusinessSettings } from "@/lib/admin-app-settings";
import { businessSettingsSchema, type BusinessSettings } from "@/lib/business-settings";

const QUERY_KEY = ["admin", "business-settings"];
const fields: { key: keyof BusinessSettings; label: string; group: string; text?: boolean; min?: number; max?: number; step?: string }[] = [
  { key: "storeDisplayName", label: "Store display name", group: "Store", text: true },
  { key: "notificationEmails", label: "Notification email recipients (comma separated)", group: "Store", text: true },
  { key: "cancelWindowHours", label: "Cancellation window (hours)", group: "Orders", min: 1, max: 8760 },
  { key: "unpaidOrderHoldMinutes", label: "Unpaid order hold (minutes, new orders only)", group: "Orders", min: 5, max: 1440 },
  { key: "returnWindowDays", label: "Return and exchange window (days)", group: "Orders", min: 1, max: 365 },
  { key: "freeShippingThresholdMinor", label: "Free shipping threshold (₹, 0 for all orders)", group: "Orders", min: 0, step: "0.01" },
  { key: "pickupDelayHours", label: "Pickup delay (hours)", group: "Shipping", min: 1, max: 8760 },
  { key: "pickupLocation", label: "Shiprocket pickup location name", group: "Shipping", text: true },
  { key: "pickupPostcode", label: "Pickup postcode (6 digits)", group: "Shipping", text: true },
  { key: "defaultWeightKg", label: "Default parcel weight (kg)", group: "Shipping", min: 0.05, max: 1000, step: "0.01" },
  { key: "packageLengthCm", label: "Package length (cm)", group: "Shipping", min: 0.1, max: 200, step: "0.1" },
  { key: "packageBreadthCm", label: "Package breadth (cm)", group: "Shipping", min: 0.1, max: 200, step: "0.1" },
  { key: "packageHeightCm", label: "Package height (cm)", group: "Shipping", min: 0.1, max: 200, step: "0.1" },
  { key: "courierId", label: "Preferred courier ID (optional)", group: "Shipping", min: 1 },
];

function toDraft(settings: BusinessSettings): Record<string, string> {
  return Object.fromEntries(Object.entries(settings).map(([key, value]) => [key,
    key === "notificationEmails" ? (value as string[]).join(", ") :
    key === "freeShippingThresholdMinor" ? String(Number(value) / 100) : String(value ?? ""),
  ]));
}

function SettingsForm({ initial }: { initial: BusinessSettings }) {
  const [draft, setDraft] = useState(() => toDraft(initial));
  const [error, setError] = useState("");
  const client = useQueryClient();
  const { showToast } = useToast();
  const save = useMutation({
    mutationFn: updateBusinessSettings,
    onSuccess: (settings) => {
      client.setQueryData(QUERY_KEY, settings);
      void client.invalidateQueries({ queryKey: ["storefront", "settings"] });
      setError("");
      showToast({ title: "Business settings", description: "Settings saved." });
    },
    onError: (err: Error) => setError(err.message || "Could not save settings."),
  });
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const values = Object.fromEntries(fields.map(({ key, text }) => [key,
      key === "notificationEmails" ? draft[key].split(",").map(s => s.trim()).filter(Boolean) :
      key === "courierId" && !draft[key].trim() ? null :
      key === "freeShippingThresholdMinor" ? Math.round(Number(draft[key]) * 100) :
      text ? draft[key] : Number(draft[key]),
    ]));
    const parsed = businessSettingsSchema.safeParse(values);
    if (!parsed.success) {
      const issue = parsed.error.issues[0];
      const key = String(issue.path[0]);
      setError(`${fields.find(field => field.key === key)?.label ?? "Settings"}: ${issue.message}`);
      document.getElementById(`business-${key}`)?.focus();
      return;
    }
    save.mutate(parsed.data);
  }
  return <form onSubmit={submit} className="space-y-5">
    <p className="text-sm text-[var(--color-muted)]">Changes take effect shortly after saving. Notification recipients receive order alerts; they do not receive admin access.</p>
    {['Store', 'Orders', 'Shipping'].map(group => <fieldset key={group} disabled={save.isPending} className="space-y-3">
      <legend className="mb-2 font-semibold">{group}</legend>
      <div className="grid gap-4 sm:grid-cols-2">
        {fields.filter(field => field.group === group).map(field => <label key={field.key} htmlFor={`business-${field.key}`} className="block space-y-1 text-sm">
          <span>{field.label}</span>
          <Input id={`business-${field.key}`} type={field.text ? "text" : "number"}
            required={field.key !== "courierId" && field.key !== "notificationEmails" && field.key !== "pickupPostcode"}
            min={field.min} max={field.max} step={field.step ?? "1"}
            maxLength={field.key === "pickupPostcode" ? 6 : field.key === "notificationEmails" ? 5100 : field.key === "storeDisplayName" ? 160 : 100}
            pattern={field.key === "pickupPostcode" ? "[1-9][0-9]{5}" : undefined}
            value={draft[field.key]} onChange={event => setDraft({ ...draft, [field.key]: event.target.value })} />
        </label>)}
      </div>
    </fieldset>)}
    {error && <p data-error="true" role="alert" className="text-sm text-[var(--color-error)]">{error}</p>}
    <div className="flex gap-3">
      <Button type="submit" disabled={save.isPending}>{save.isPending ? "Saving…" : "Save business settings"}</Button>
      <Button type="button" variant="outline" disabled={save.isPending} onClick={() => { setDraft(toDraft(initial)); setError(""); }}>Reset</Button>
    </div>
  </form>;
}

export function BusinessSettingsCard() {
  const query = useQuery({ queryKey: QUERY_KEY, queryFn: fetchBusinessSettings });
  return <AdminTableCard title="Business settings" icon={<Settings className="h-4 w-4" />}>
    {query.isLoading && <FormSkeleton label="Loading business settings" />}
    {query.isError && <div role="alert">Could not load business settings. <Button variant="outline" onClick={() => void query.refetch()}>Retry</Button></div>}
    {query.data && <SettingsForm key={JSON.stringify(query.data)} initial={query.data} />}
  </AdminTableCard>;
}
