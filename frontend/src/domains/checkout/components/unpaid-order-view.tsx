"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Clock3, ShieldAlert, type LucideIcon } from "lucide-react";
import type { TimelineStep } from "@/components/status-timeline";
import { Button } from "@/components/ui/button";
import { textActionClass } from "@/components/ui/text-action";
import { useToast } from "@/components/ui/toast";
import { PaymentResult } from "@/domains/checkout/components/payment-result";
import { useRazorpayCheckout } from "@/hooks/use-razorpay-checkout";
import { fetchApiEnvelope } from "@/lib/api-envelope";
import { notifyCartChanged } from "@/lib/cart-events";
import { checkoutResultHandlers } from "@/lib/checkout-result";
import { formatHoldTime, type UnpaidOrderState } from "@/lib/unpaid-order";

type ViewState = UnpaidOrderState | "loading" | "error" | "no_order";
type Copy = { badge?: string; heading: string; body: string; icon: LucideIcon; steps: TimelineStep[] };

const REVIEW_STEPS: TimelineStep[] = [
  { label: "Order created", state: "done" },
  { label: "Checking your payment", state: "current" },
  { label: "Order confirmation", state: "pending" },
];
const RELEASED_STEPS: TimelineStep[] = [
  { label: "Order created", state: "done" },
  { label: "Hold ended", state: "done" },
  { label: "Items back in your bag", state: "current" },
];
const PAYABLE_STEPS: TimelineStep[] = [
  { label: "Order created", state: "done" },
  { label: "Payment", detail: "Waiting for you to pay", state: "current" },
  { label: "Order confirmation", state: "pending" },
];

const NOT_COMPLETED = "Payment not completed";

const COPY: Record<ViewState, Copy> = {
  loading: {
    badge: NOT_COMPLETED,
    heading: "Checking your order",
    body: "One moment while we check whether your items are still on hold.",
    icon: Clock3,
    steps: PAYABLE_STEPS,
  },
  payable: { badge: NOT_COMPLETED, heading: "Your items are on hold", body: "", icon: Clock3, steps: PAYABLE_STEPS },
  confirming: {
    heading: "We're confirming your payment",
    body: "Please don't pay again or place another order. We'll update this order as soon as it's confirmed.",
    icon: Clock3,
    steps: REVIEW_STEPS,
  },
  needs_review: {
    heading: "Our team is checking your payment",
    body: "Please don't pay again. We'll contact you about this order.",
    icon: ShieldAlert,
    steps: REVIEW_STEPS,
  },
  paid: {
    heading: "This order is already paid",
    body: "You can follow it from your orders.",
    icon: Clock3,
    steps: [
      { label: "Order created", state: "done" },
      { label: "Payment", state: "done" },
      { label: "Processing", state: "current" },
    ],
  },
  released: {
    badge: NOT_COMPLETED,
    heading: "The hold on your items has ended",
    body: "Your items are going back to your bag, which can take a minute or two. You can order them again if they're still in stock. If money left your account, please contact us.",
    icon: Clock3,
    steps: RELEASED_STEPS,
  },
  unavailable: {
    badge: NOT_COMPLETED,
    heading: "This order can't be paid online",
    body: "Check its status in your orders, or contact us for help.",
    icon: ShieldAlert,
    steps: PAYABLE_STEPS,
  },
  error: {
    badge: NOT_COMPLETED,
    heading: "We couldn't check your order",
    body: "Your items may still be on hold. Please try again.",
    icon: ShieldAlert,
    steps: PAYABLE_STEPS,
  },
  no_order: {
    heading: "We could not complete your payment",
    body: "Go back to your bag to try again.",
    icon: ShieldAlert,
    steps: PAYABLE_STEPS,
  },
};

const TICK_MS = 5_000;
/** The backend releases expired orders once a minute, so look at the bag again after that. */
const BAG_RECHECK_MS = 75_000;

function useUnpaidOrder(orderId: string) {
  const [state, setState] = useState<ViewState>(orderId ? "loading" : "no_order");
  const [secondsLeft, setSecondsLeft] = useState(0);
  const deadlineRef = useRef(0);

  const refresh = useCallback((): Promise<void> => {
    if (!orderId) return Promise.resolve();
    return fetchApiEnvelope<{ state: UnpaidOrderState; secondsLeft: number }>(
      `/api/checkout/pay-order?orderId=${encodeURIComponent(orderId)}`,
      { cache: "no-store" }
    ).then(
      (result) => {
        deadlineRef.current = Date.now() + result.secondsLeft * 1000;
        setSecondsLeft(result.secondsLeft);
        setState(result.state);
      },
      () => setState("error")
    );
  }, [orderId]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (state !== "payable") return;
    const timer = window.setInterval(() => {
      const left = Math.max(0, Math.round((deadlineRef.current - Date.now()) / 1000));
      setSecondsLeft(left);
      if (left === 0) void refresh();
    }, TICK_MS);
    return () => window.clearInterval(timer);
  }, [refresh, state]);

  useEffect(() => {
    // Also runs on arrival: placing the order emptied the bag, so its count needs a refresh.
    notifyCartChanged();
    if (state !== "released") return;
    const timer = window.setTimeout(notifyCartChanged, BAG_RECHECK_MS);
    return () => window.clearTimeout(timer);
  }, [state]);

  return { state, secondsLeft, refresh };
}

type UnpaidOrderViewProps = { orderId: string; reason?: string };

export function UnpaidOrderView({ orderId, reason: initialReason = "" }: UnpaidOrderViewProps) {
  const router = useRouter();
  const { showToast } = useToast();
  const { paymentMessage, paymentError, paymentLoading, resumePayment } = useRazorpayCheckout();
  const { state, secondsLeft, refresh } = useUnpaidOrder(orderId);
  const [reason, setReason] = useState(initialReason);
  const [cancelling, setCancelling] = useState(false);
  const [cancelError, setCancelError] = useState("");

  const payNow = async () => {
    setReason("");
    setCancelError("");
    const opened = await resumePayment(orderId, {
      ...checkoutResultHandlers(router.push),
      onFailure: ({ reason: latest }) => {
        setReason(latest ?? "");
        void refresh();
      },
    });
    if (!opened) void refresh();
  };

  const cancelOrder = async () => {
    setCancelling(true);
    setCancelError("");
    try {
      await fetchApiEnvelope(`/api/account/orders/${encodeURIComponent(orderId)}/cancel`, { method: "POST" });
      notifyCartChanged();
      showToast({ title: "Order cancelled", description: "Your items are back in your bag." });
      router.push("/bag");
    } catch {
      setCancelError("We couldn't cancel this order. Please try again.");
      setCancelling(false);
      void refresh();
    }
  };

  const copy = COPY[state];
  const busy = paymentLoading || cancelling;
  const body =
    state === "payable"
      ? `We're holding your items for another ${formatHoldTime(secondsLeft)}. Pay before then to confirm your order.`
      : copy.body;
  const problem = cancelError || (paymentError ? paymentMessage : "") || (state === "payable" ? reason : "");

  return (
    <PaymentResult
      icon={copy.icon}
      badge={copy.badge}
      heading={copy.heading}
      body={body}
      orderLabel={orderId ? `${state === "payable" || state === "loading" ? "Unpaid order" : "Order"} ${orderId}` : undefined}
      alert={problem ? (
        <p
          role="alert"
          className="mt-4 rounded-md border border-[var(--color-error)] bg-[var(--color-error)]/10 px-4 py-3 text-sm text-[var(--color-error)]"
        >
          {problem}
        </p>
      ) : null}
      actions={
        <Actions
          state={state}
          busy={busy}
          paying={paymentLoading}
          cancelling={cancelling}
          onPay={() => void payNow()}
          onCancel={() => void cancelOrder()}
          onRetry={() => void refresh()}
        />
      }
      links={<Link href="/contact" className={textActionClass}>Contact support</Link>}
      steps={copy.steps}
    />
  );
}

type ActionsProps = {
  state: ViewState;
  busy: boolean;
  paying: boolean;
  cancelling: boolean;
  onPay: () => void;
  onCancel: () => void;
  onRetry: () => void;
};

function Actions({ state, busy, paying, cancelling, onPay, onCancel, onRetry }: ActionsProps) {
  if (state === "loading" || state === "payable") {
    const disabled = busy || state === "loading";
    return (
      <>
        <Button type="button" size="lg" onClick={onPay} disabled={disabled}>
          {paying ? "Opening payment..." : "Pay now"}
        </Button>
        <Button type="button" size="lg" variant="outline" data-destructive={true} onClick={onCancel} disabled={disabled}>
          {cancelling ? "Cancelling..." : "Cancel order"}
        </Button>
      </>
    );
  }
  if (state === "released" || state === "no_order") {
    return (
      <Button asChild size="lg">
        <Link href="/bag">Go to bag</Link>
      </Button>
    );
  }
  return (
    <>
      {state === "error" ? (
        <Button type="button" size="lg" onClick={onRetry}>
          Try again
        </Button>
      ) : null}
      <Button asChild size="lg" variant={state === "error" ? "outline" : "default"}>
        <Link href="/profile">View orders</Link>
      </Button>
    </>
  );
}
