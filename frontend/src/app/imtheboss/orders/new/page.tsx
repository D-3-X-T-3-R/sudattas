"use client";

import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useMutation } from "@tanstack/react-query";
import { ArrowLeft } from "lucide-react";
import { AdminPageShell } from "@/components/admin/admin-page-shell";
import { AdminTableCard } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import type { CustomerListRow } from "@/lib/admin-queries";
import { newAdminOrderKey, placeOrderAdmin } from "@/lib/admin-order-create";
import {
  OrderCreateCustomerCard,
} from "@/domains/admin/orders/components/order-create-customer-card";
import {
  OrderCreateLineItems,
  type OrderLineDraft,
} from "@/domains/admin/orders/components/order-create-line-items";
import { Dialog, DialogContent, DialogDescription } from "@/components/ui/dialog";
import { NativeSelect } from "@/components/ui/native-select";

/** Part of the backend's refusal when an order has more of a product than its limit. */
const OVER_LIMIT = /is limited to \d+ per order/;

export default function AdminCreateOrderPage() {
  const router = useRouter();
  const [selectedCustomer, setSelectedCustomer] = useState<CustomerListRow | null>(null);
  const [selectedAddressId, setSelectedAddressId] = useState("");
  const [paymentMethod, setPaymentMethod] = useState<"cod" | "prepaid">("cod");
  const [lines, setLines] = useState<OrderLineDraft[]>([]);
  const [submitError, setSubmitError] = useState("");
  const [limitWarning, setLimitWarning] = useState("");
  // Kept for the whole visit, so clicking again after a timeout cannot make a second order.
  const [orderKey] = useState(newAdminOrderKey);

  const createMutation = useMutation({
    mutationFn: async (allowOverLimit: boolean) => {
      if (!selectedCustomer) throw new Error("Select a customer.");
      if (!selectedAddressId) throw new Error("Select or add a shipping address.");
      if (lines.length === 0) throw new Error("Add at least one line item.");

      const order = {
        userId: selectedCustomer.userId,
        shippingAddressId: selectedAddressId,
        paymentMethod,
        lineItems: lines.map((l) => ({
          variantId: l.variantId,
          quantity: l.quantity,
          pricePaise: String((Number(l.unitPricePaise) || 0) * (Number(l.quantity) || 0)),
        })),
        ...(allowOverLimit ? { allowOverLimit } : {}),
      };
      return placeOrderAdmin(order, orderKey);
    },
    onSuccess: (orderId) => router.push(`/imtheboss/orders/${orderId}`),
    onError: (err: Error) => {
      if (OVER_LIMIT.test(err.message)) setLimitWarning(err.message);
      else setSubmitError(err.message || "Failed to create order.");
    },
  });

  const submit = (allowOverLimit: boolean) => {
    setSubmitError("");
    setLimitWarning("");
    createMutation.mutate(allowOverLimit);
  };

  return (
    <AdminPageShell
      action={
        <Button variant="outline" size="sm" asChild>
          <Link href="/imtheboss/orders" className="gap-1" aria-label="Back to orders">
            <ArrowLeft className="h-4 w-4" />
            Orders
          </Link>
        </Button>
      }
    >
      <div className="space-y-5 lg:space-y-6">
        <OrderCreateCustomerCard
          selectedCustomer={selectedCustomer}
          setSelectedCustomer={setSelectedCustomer}
          selectedAddressId={selectedAddressId}
          setSelectedAddressId={setSelectedAddressId}
        />

        <AdminTableCard title="Payment method">
          <label className="text-sm text-[var(--color-muted)]">
            How did the customer pay?
            <NativeSelect
              value={paymentMethod}
              onChange={(e) => setPaymentMethod(e.target.value as "cod" | "prepaid")}
              className="mt-1 block max-w-md"
            >
              <option value="cod">Cash on delivery</option>
              <option value="prepaid">Prepaid (already paid outside the site)</option>
            </NativeSelect>
            <span className="mt-1 block max-w-md text-xs leading-relaxed text-[var(--color-muted)]">
              Neither option collects payment here. There is no live payment step for an
              admin-placed order. Both are recorded as already settled the moment you click
              &ldquo;Create order&rdquo;, exactly like a real cash-on-delivery order; this field
              only records how the customer actually paid, for accounting.
            </span>
          </label>
        </AdminTableCard>

        <OrderCreateLineItems
          lines={lines}
          onAdd={(line) => setLines((prev) => [...prev, line])}
          onRemove={(key) => setLines((prev) => prev.filter((l) => l.key !== key))}
        />

        <div className="sticky bottom-[calc(var(--admin-dock)_+_0.75rem)] z-10 flex items-center gap-3 rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-white/95 p-3 shadow-[var(--shadow-soft)] backdrop-blur">
          <Button
            type="button"
            disabled={createMutation.isPending}
            onClick={() => submit(false)}
          >
            {createMutation.isPending ? "Creating…" : "Create order"}
          </Button>
          {submitError && (
            <p data-error="true" className="text-sm text-[var(--color-error)]" role="alert">
              {submitError}
            </p>
          )}
        </div>
      </div>

      <Dialog open={limitWarning !== ""} onOpenChange={(open) => !open && setLimitWarning("")}>
        <DialogContent className="sm:max-w-md" title="Above the order limit" hasDescription>
          <DialogDescription className="text-sm leading-relaxed text-[var(--color-ink)]">
            {limitWarning}. Customers can&apos;t order more than this, but you can place this order
            for them anyway.
          </DialogDescription>
          <div className="mt-5 flex flex-wrap justify-end gap-2">
            <Button type="button" variant="outline" onClick={() => setLimitWarning("")}>
              Go back
            </Button>
            <Button type="button" onClick={() => submit(true)}>
              Place order anyway
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </AdminPageShell>
  );
}
