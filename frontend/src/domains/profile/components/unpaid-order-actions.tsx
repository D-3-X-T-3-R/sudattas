"use client";

import type { ReactNode } from "react";
import { useRouter } from "next/navigation";
import { Button } from "@/components/ui/button";
import { useRazorpayCheckout } from "@/hooks/use-razorpay-checkout";
import { checkoutResultHandlers } from "@/lib/checkout-result";

type UnpaidOrderActionsProps = {
  orderId: string;
  payableUntil: string | null;
  /** Called when payment didn't go through, so the order can be reloaded. */
  onChanged: () => void;
  /** Shown beside "Pay now", such as "Cancel order". */
  children?: ReactNode;
};

export function UnpaidOrderActions({ orderId, payableUntil, onChanged, children }: UnpaidOrderActionsProps) {
  const router = useRouter();
  const { paymentMessage, paymentError, paymentLoading, resumePayment } = useRazorpayCheckout();

  if (!payableUntil) {
    return (
      <p className="pb-2 text-sm text-[var(--color-muted)]">
        The hold has ended. This order is being cancelled and its items are going back to your bag.
      </p>
    );
  }

  const heldUntil = new Date(payableUntil).toLocaleString("en-IN", {
    day: "numeric",
    month: "short",
    hour: "numeric",
    minute: "2-digit",
  });
  const payNow = async () => {
    const opened = await resumePayment(orderId, checkoutResultHandlers(router.push));
    if (!opened) onChanged();
  };

  return (
    <div>
      <p className="text-sm text-[var(--color-ink)]">We&apos;re holding this order until {heldUntil}.</p>
      {paymentError && paymentMessage ? (
        <p role="alert" className="mt-2 text-sm text-[var(--color-error)]">
          {paymentMessage}
        </p>
      ) : null}
      <div className="mt-2 flex flex-wrap items-center gap-x-5 pb-2">
        <Button type="button" size="sm" onClick={() => void payNow()} disabled={paymentLoading}>
          {paymentLoading ? "Opening payment..." : "Pay now"}
        </Button>
        {children}
      </div>
    </div>
  );
}
