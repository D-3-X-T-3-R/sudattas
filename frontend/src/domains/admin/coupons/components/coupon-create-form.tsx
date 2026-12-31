"use client";

import { validatedRupeesToPaise, validatedWholeNumber } from "@/lib/admin-form-validation";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AdminField, AdminTableCard } from "@/components/admin/admin-cards";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { createCouponAdmin } from "@/lib/admin-coupons";
import { NativeSelect } from "@/components/ui/native-select";
import { toLocalInput, toRfc3339FromLocalInput } from "@/domains/admin/coupons/coupon-dates";

type Audience = "everyone" | "first_order" | "loyal";

export function CouponCreateForm() {
  const queryClient = useQueryClient();
  const [code, setCode] = useState("");
  const [discountType, setDiscountType] = useState<"percentage" | "fixed_amount">("percentage");
  const [discountValue, setDiscountValue] = useState("");
  const [minOrderValue, setMinOrderValue] = useState("");
  const [maxDiscount, setMaxDiscount] = useState("");
  const [usageLimit, setUsageLimit] = useState("");
  const [maxUsesPerCustomer, setMaxUsesPerCustomer] = useState("");
  const [audience, setAudience] = useState<Audience>("everyone");
  const [deliveredOrders, setDeliveredOrders] = useState("");
  const [startsAt, setStartsAt] = useState(() => toLocalInput(new Date()));
  const [endsAt, setEndsAt] = useState("");
  const [error, setError] = useState("");

  const createMutation = useMutation({
    mutationFn: () =>
      createCouponAdmin({
        code: code.trim().toUpperCase(),
        discountType,
        discountValue:
          discountType === "fixed_amount"
            ? validatedRupeesToPaise(discountValue, "Discount")
            : validatedWholeNumber(discountValue, "Percentage discount", 1, 100),
        minOrderValuePaise: minOrderValue.trim() ? validatedRupeesToPaise(minOrderValue, "Minimum order", true) : null,
        maxDiscountPaise:
          discountType === "percentage" && maxDiscount.trim() ? validatedRupeesToPaise(maxDiscount, "Maximum discount") : null,
        usageLimit: usageLimit.trim() ? validatedWholeNumber(usageLimit, "Usage limit") : null,
        maxUsesPerCustomer: maxUsesPerCustomer.trim() ? validatedWholeNumber(maxUsesPerCustomer, "Uses per customer") : null,
        firstOrderOnly: audience === "first_order",
        minDeliveredOrders: audience === "loyal" ? validatedWholeNumber(deliveredOrders, "Delivered orders needed", 1, 1000) : null,
        startsAt: toRfc3339FromLocalInput(startsAt),
        endsAt: endsAt.trim() ? toRfc3339FromLocalInput(endsAt) : null,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["admin", "coupons"] });
      setCode("");
      setDiscountValue("");
      setMinOrderValue("");
      setMaxDiscount("");
      setUsageLimit("");
      setMaxUsesPerCustomer("");
      setAudience("everyone");
      setDeliveredOrders("");
      setEndsAt("");
      setError("");
    },
    onError: (err: Error) => setError(err.message || "Failed to create coupon."),
  });

  const canSubmit = code.trim().length > 0 && discountValue.trim().length > 0 && startsAt.trim().length > 0 &&
    (audience !== "loyal" || deliveredOrders.trim().length > 0);

  return (
    <AdminTableCard title="Create a coupon">
      <p className="mb-4 text-sm text-[var(--color-muted)]">Coupons work with online payment only, not cash on delivery.</p>
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <AdminField label="Code">
          <Input
            maxLength={64}
            value={code}
            onChange={(e) => setCode(e.target.value.toUpperCase())}
            placeholder="e.g. WELCOME20"
            className="uppercase"
          />
        </AdminField>
        <AdminField label="Discount type">
          <NativeSelect
            value={discountType}
            onChange={(e) => setDiscountType(e.target.value as "percentage" | "fixed_amount")}
          >
            <option value="percentage">Percentage off</option>
            <option value="fixed_amount">Fixed amount off</option>
          </NativeSelect>
        </AdminField>
        <AdminField label={discountType === "percentage" ? "Discount (%)" : "Discount (₹)"}>
          <Input
            value={discountValue}
            onChange={(e) => setDiscountValue(e.target.value)}
            placeholder="e.g. 10"
            inputMode="decimal"
          />
        </AdminField>
        {discountType === "percentage" ? (
          <AdminField label="Maximum discount (₹, optional)">
            <Input
              value={maxDiscount}
              onChange={(e) => setMaxDiscount(e.target.value)}
              placeholder="e.g. 1000"
              inputMode="decimal"
            />
          </AdminField>
        ) : null}
        <AdminField label="Minimum order (₹, optional)">
          <Input
            value={minOrderValue}
            onChange={(e) => setMinOrderValue(e.target.value)}
            placeholder="e.g. 2000"
            inputMode="decimal"
          />
        </AdminField>
        <AdminField label="Who can use it">
          <NativeSelect value={audience} onChange={(e) => setAudience(e.target.value as Audience)}>
            <option value="everyone">Everyone</option>
            <option value="first_order">First order only</option>
            <option value="loyal">Loyal customers</option>
          </NativeSelect>
        </AdminField>
        {audience === "loyal" ? (
          <AdminField label="Delivered orders needed">
            <Input
              value={deliveredOrders}
              onChange={(e) => setDeliveredOrders(e.target.value)}
              placeholder="e.g. 5"
              inputMode="numeric"
              maxLength={4}
            />
          </AdminField>
        ) : null}
        <AdminField label="Total uses (optional)">
          <Input
            inputMode="numeric" maxLength={10}
            value={usageLimit}
            onChange={(e) => setUsageLimit(e.target.value)}
            placeholder="e.g. 100"
          />
        </AdminField>
        <AdminField label="Uses per customer (optional)">
          <Input
            value={maxUsesPerCustomer}
            onChange={(e) => setMaxUsesPerCustomer(e.target.value)}
            placeholder="e.g. 1"
            inputMode="numeric"
          />
        </AdminField>
        <AdminField label="Starts at">
          <Input
            type="datetime-local"
            value={startsAt}
            onChange={(e) => setStartsAt(e.target.value)}
           
          />
        </AdminField>
        <AdminField label="Ends at (optional)">
          <Input
            type="datetime-local"
            value={endsAt}
            onChange={(e) => setEndsAt(e.target.value)}
           
          />
        </AdminField>
      </div>
      {audience !== "everyone" ? (
        <p className="mt-3 text-sm text-[var(--color-muted)]">
          {audience === "first_order"
            ? "Checked per account. Cancelled orders and unpaid orders that expired don't count as an earlier order."
            : "Checked per account. One checkout is one order, however many items it has. Orders that were fully cancelled or refunded don't count."}
        </p>
      ) : null}
      <Button
        type="button"
        className="mt-4"
        disabled={!canSubmit || createMutation.isPending}
        onClick={() => createMutation.mutate()}
      >
        {createMutation.isPending ? "Creating…" : "Create coupon"}
      </Button>
      {error && (
        <p data-error="true" className="mt-2 text-sm text-[var(--color-error)]" role="alert">
          {error}
        </p>
      )}
    </AdminTableCard>
  );
}
