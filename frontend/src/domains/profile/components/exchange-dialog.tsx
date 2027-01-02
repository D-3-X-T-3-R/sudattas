import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { NativeSelect } from "@/components/ui/native-select";
import { Textarea } from "@/components/ui/textarea";

export type ExchangeRequestContext = {
  orderId: string;
  orderDetailId: string;
  productName: string;
  currentSizeName: string;
  sizeOptions: Array<{ variantId?: string; sizeName?: string; quantity?: number }>;
};

type ExchangeDialogProps = {
  context: ExchangeRequestContext | null;
  onClose: () => void;
  onSubmit: (orderId: string, orderDetailId: string, desiredVariantId: string, reason: string) => Promise<void>;
};

const labelClass = "mb-1 block text-xs text-[var(--color-muted)]";

function ExchangeForm({ context, onClose, onSubmit }: ExchangeDialogProps & { context: ExchangeRequestContext }) {
  const [desiredVariantId, setDesiredVariantId] = useState("");
  const [reason, setReason] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const submit = async () => {
    setSubmitting(true);
    try {
      await onSubmit(context.orderId, context.orderDetailId, desiredVariantId, reason.trim());
      onClose();
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="space-y-4">
      <p className="text-sm text-[var(--color-ink)]">
        {context.productName}
        {context.currentSizeName ? <span className="text-[var(--color-muted)]"> · Size {context.currentSizeName}</span> : null}
      </p>
      <div>
        <label htmlFor="exchange-size" className={labelClass}>New size</label>
        <NativeSelect id="exchange-size" value={desiredVariantId} onChange={(event) => setDesiredVariantId(event.target.value)}>
          <option value="">Select a size</option>
          {context.sizeOptions.map((option) => (
            <option key={option.variantId} value={option.variantId} disabled={option.quantity === 0}>
              {option.sizeName || "Size"}
              {option.quantity === 0 ? " (out of stock)" : ""}
            </option>
          ))}
        </NativeSelect>
      </div>
      <div>
        <label htmlFor="exchange-reason" className={labelClass}>Reason for exchange</label>
        <Textarea
          id="exchange-reason"
          required
          maxLength={500}
          rows={3}
          value={reason}
          onChange={(event) => setReason(event.target.value)}
          placeholder="e.g. runs a size small"
        />
      </div>
      <div className="flex flex-wrap gap-2">
        <Button type="button" onClick={() => void submit()} disabled={submitting || !desiredVariantId || !reason.trim()}>
          {submitting ? "Submitting..." : "Submit exchange"}
        </Button>
        <Button type="button" variant="outline" onClick={onClose}>Cancel</Button>
      </div>
    </div>
  );
}

export function ExchangeDialog(props: ExchangeDialogProps) {
  const { context, onClose } = props;
  return (
    <Dialog open={!!context} onOpenChange={(open) => { if (!open) onClose(); }}>
      <DialogContent title="Request exchange" className="max-w-md">
        {context ? <ExchangeForm key={context.orderDetailId} {...props} context={context} /> : null}
      </DialogContent>
    </Dialog>
  );
}
