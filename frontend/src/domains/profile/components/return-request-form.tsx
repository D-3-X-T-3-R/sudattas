import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";

/** Pick items and give one reason for returning them. */
export function ReturnRequestForm({ orderId, items, onSubmit }: {
  orderId: string;
  items: Array<{ orderDetailId: string; name: string }>;
  onSubmit: (orderDetailIds: string[], reason: string) => Promise<void>;
}) {
  const [selected, setSelected] = useState<string[]>([]);
  const [reason, setReason] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const toggle = (id: string) =>
    setSelected((current) => (current.includes(id) ? current.filter((value) => value !== id) : [...current, id]));

  const submit = async () => {
    setSubmitting(true);
    try {
      await onSubmit(selected, reason.trim());
      setSelected([]);
      setReason("");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="space-y-3 p-4 text-sm lg:px-6">
      <p className="font-semibold text-[var(--color-ink)]">Request return</p>
      {items.map((item) => (
        <label key={item.orderDetailId} className="flex min-h-11 cursor-pointer items-center gap-2 text-[var(--color-ink)]">
          <input
            type="checkbox"
            checked={selected.includes(item.orderDetailId)}
            onChange={() => toggle(item.orderDetailId)}
            disabled={submitting}
            className="h-4 w-4 accent-[var(--color-green)]"
          />
          {item.name}
        </label>
      ))}
      <div>
        <label htmlFor={`return-reason-${orderId}`} className="mb-1 block text-xs text-[var(--color-muted)]">Reason for return</label>
        <Textarea id={`return-reason-${orderId}`} required maxLength={500} rows={2} value={reason} onChange={(event) => setReason(event.target.value)} />
      </div>
      <Button type="button" variant="outline" size="sm" onClick={() => void submit()} disabled={submitting || !selected.length || !reason.trim()}>
        {submitting ? "Submitting..." : "Return selected items"}
      </Button>
    </div>
  );
}
