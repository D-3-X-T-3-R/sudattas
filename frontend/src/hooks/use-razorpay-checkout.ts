"use client";

import { useState, useCallback, useRef } from "react";
import { useLiveAnnouncer } from "@/components/ui/live-announcer";
import { fetchApiEnvelope } from "@/lib/api-envelope";
import { ApiEnvelopeError } from "@/lib/api-envelope";
import {
  paymentIntentSchema,
  verifyRazorpayPayloadSchema,
} from "@/lib/schemas";
import { toRouteFailureUi } from "@/lib/route-state";

declare global {
  interface Window {
    Razorpay?: new (options: Record<string, unknown>) => {
      open: () => void;
      /** Razorpay passes e.g. `{ error: { description, code, ... } }` for `payment.failed`. */
      on: (event: string, handler: (...args: unknown[]) => void) => void;
    };
  }
}

type CheckoutOutcomePayload = {
  orderId: string;
  paymentState: string;
  orderUiState: string;
  checkoutState: "paid" | "failed" | "pending" | "needs_review" | "cod";
};

type RawPaymentIntent = {
  intentId?: string;
  razorpayOrderId: string;
  razorpayKeyId: string;
  orderId: string;
  amountPaise: string;
  currency: string;
};

type PaymentCallbacks = {
  onSuccess?: (payload: CheckoutOutcomePayload) => void;
  onPending?: (payload: CheckoutOutcomePayload) => void;
  onNeedsReview?: (payload: CheckoutOutcomePayload) => void;
  onFailure?: (payload: { orderId: string; reason?: string }) => void;
};

type CheckoutInput = PaymentCallbacks & {
  shippingAddressId?: string;
  selectedCartLineIds?: string[];
  paymentMode?: "prepaid" | "cod";
  couponCode?: string;
};

function isValidRazorpayOrderId(value: string): boolean {
  return value.trim().startsWith("order_");
}

let razorpayScriptInFlight: Promise<void> | undefined;
function loadRazorpayScript(): Promise<void> {
  if (typeof window !== "undefined" && window.Razorpay)
    return Promise.resolve();
  if (razorpayScriptInFlight) return razorpayScriptInFlight;
  razorpayScriptInFlight = new Promise<void>((resolve, reject) => {
    const s = document.createElement("script");
    s.src = "https://checkout.razorpay.com/v1/checkout.js";
    const finish = (loaded: boolean) => {
      clearTimeout(timer);
      s.onload = s.onerror = null;
      if (loaded && window.Razorpay) resolve();
      else {
        s.remove();
        reject(new Error("The payment service could not load. Please retry."));
      }
    };
    const timer = setTimeout(() => finish(false), 12_000);
    s.onload = () => finish(true);
    s.onerror = () => finish(false);
    document.body.appendChild(s);
  }).finally(() => {
    razorpayScriptInFlight = undefined;
  });
  return razorpayScriptInFlight;
}

function normalizeVerifyPaymentState(rawStatus?: string | null): "paid" | "failed" | "pending" | "needs_review" {
  const status = (rawStatus ?? "").trim().toLowerCase();
  if (/needs_?review/.test(status)) return "needs_review";
  if (status.includes("failed")) return "failed";
  if (
    status.includes("paid") ||
    status.includes("captured") ||
    status.includes("confirmed") ||
    status.includes("processed")
  ) {
    return "paid";
  }
  return "pending";
}

function deriveCheckoutState(
  paymentState?: string | null,
  orderUiState?: string | null
): "paid" | "failed" | "pending" | "needs_review" {
  const normalizedOrderUiState = (orderUiState ?? "").trim().toLowerCase();
  if (normalizedOrderUiState.includes("needs_review")) return "needs_review";
  if (normalizedOrderUiState.includes("failed")) return "failed";
  if (normalizedOrderUiState.includes("pending")) return "pending";
  return normalizeVerifyPaymentState(paymentState);
}

// eslint-disable-next-line max-lines-per-function
export function useRazorpayCheckout() {
  const [paymentMessage, setPaymentMessage] = useState<string | null>(null);
  const [paymentError, setPaymentError] = useState(false);
  const [paymentLoading, setPaymentLoading] = useState(false);
  const { announce } = useLiveAnnouncer();
  const checkoutInFlightRef = useRef(false);
  const checkoutAttemptRef = useRef<{
    placeOrderKey: string;
    selection: string;
    verifyKey?: string | null;
  } | null>(null);

  const setPaymentMessageWithAnnounce = useCallback(
    (message: string | null, politeness: "polite" | "assertive" = "polite") => {
      setPaymentMessage(message);
      setPaymentError(Boolean(message) && politeness === "assertive");
      if (message) announce(message, politeness);
    },
    [announce]
  );

  const accountErrorMessage = useCallback((error: unknown): string => {
    if (error instanceof ApiEnvelopeError && error.message?.trim()) {
      return error.message;
    }
    return toRouteFailureUi("account", error).message;
  }, []);

  const resetAttempt = useCallback(() => {
    checkoutAttemptRef.current = null;
    checkoutInFlightRef.current = false;
    setPaymentLoading(false);
  }, []);

  /** Opens Razorpay for an order that already exists. Used by checkout and by "Pay now". */
  // eslint-disable-next-line max-lines-per-function
  const openPaymentWindow = useCallback(({ orderId, rawIntent, verifyKey, holdSecondsLeft, callbacks }: {
    orderId: string;
    rawIntent?: RawPaymentIntent | null;
    verifyKey?: string | null;
    holdSecondsLeft?: number | null;
    callbacks: PaymentCallbacks;
  }) => {
    const raw = rawIntent;
    if (!raw?.razorpayKeyId || !raw?.razorpayOrderId) {
      setPaymentMessageWithAnnounce(
        "No Razorpay key/order returned. Please retry in a moment."
      );
      resetAttempt();
      return;
    }
    const parsed = paymentIntentSchema.safeParse(raw);
    if (!parsed.success) {
      setPaymentMessageWithAnnounce("Invalid payment intent response.", "assertive");
      resetAttempt();
      return;
    }
    const intent = parsed.data;
    if (!isValidRazorpayOrderId(intent.razorpayOrderId)) {
      setPaymentMessageWithAnnounce(
        "Invalid Razorpay order ID. Please retry checkout.",
        "assertive"
      );
      resetAttempt();
      return;
    }

    let finalized = false;
    let lastFailureReason: string | null = null;
    const finalizeOnce = (fn: () => void) => {
      if (finalized) return;
      finalized = true;
      fn();
      resetAttempt();
    };

    const options = {
      key: intent.razorpayKeyId,
      amount: intent.amountPaise,
      currency: intent.currency || "INR",
      order_id: intent.razorpayOrderId,
      name: "Sudatta's",
      // Close the window when the stock hold ends, so nobody pays for a released item.
      ...(holdSecondsLeft ? { timeout: Math.max(1, Math.floor(holdSecondsLeft)) } : {}),
      modal: {
        ondismiss: () => {
          finalizeOnce(() => {
            const reason = lastFailureReason ?? "Payment window was closed before completion.";
            if (callbacks.onFailure) {
              callbacks.onFailure({ orderId, reason });
              return;
            }
            setPaymentMessageWithAnnounce("Payment was not completed. You can retry safely.", "assertive");
          });
        },
      },
      handler: async function (response: {
        razorpay_payment_id: string;
        razorpay_order_id: string;
        razorpay_signature: string;
      }) {
        try {
          const verifyResult = await fetchApiEnvelope<{
            verified: boolean;
            paymentState: string;
            orderStatusId: string | null;
            orderUiState: string;
          }>("/api/checkout/verify-payment", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              orderId,
              razorpayPaymentId: response.razorpay_payment_id,
              razorpayOrderId: response.razorpay_order_id,
              razorpaySignature: response.razorpay_signature,
              idempotencyKey: verifyKey,
            }),
          });

          const verifyParsed = verifyRazorpayPayloadSchema.safeParse({
            verified: verifyResult.verified,
            paymentIntent: { status: verifyResult.paymentState },
          });

          const checkoutState = deriveCheckoutState(
            verifyResult.paymentState,
            verifyResult.orderUiState
          );
          if (verifyParsed.success && verifyResult.verified) {
            const basePayload = {
              orderId,
              paymentState: checkoutState,
              orderUiState: verifyResult.orderUiState,
            };

            if (checkoutState === "failed") {
              finalizeOnce(() => {
                if (callbacks.onFailure) {
                  callbacks.onFailure({
                    orderId,
                    reason: "Payment was not completed. You can retry safely.",
                  });
                  return;
                }
                setPaymentMessageWithAnnounce("Payment was not completed. You can retry safely.", "assertive");
              });
              return;
            }

            if (checkoutState === "needs_review") {
              finalizeOnce(() => {
                const payload: CheckoutOutcomePayload = {
                  ...basePayload,
                  checkoutState: "needs_review",
                };
                if (callbacks.onNeedsReview) {
                  callbacks.onNeedsReview(payload);
                  return;
                }
                setPaymentMessageWithAnnounce(
                  "We received your payment update, but it needs manual verification. We'll contact you if action is needed.",
                  "polite"
                );
              });
              return;
            }

            if (checkoutState === "pending") {
              finalizeOnce(() => {
                const payload: CheckoutOutcomePayload = {
                  ...basePayload,
                  checkoutState: "pending",
                };
                if (callbacks.onPending) {
                  callbacks.onPending(payload);
                  return;
                }
                setPaymentMessageWithAnnounce(
                  "We're confirming your payment. Please don't place another order yet.",
                  "polite"
                );
              });
              return;
            }

            finalizeOnce(() => {
              const payload: CheckoutOutcomePayload = {
                ...basePayload,
                checkoutState: "paid",
              };
              if (callbacks.onSuccess) {
                callbacks.onSuccess(payload);
                return;
              }
              setPaymentMessageWithAnnounce("Payment verified and order confirmed.");
            });
            return;
          }

          finalizeOnce(() => {
            if (callbacks.onFailure) {
              callbacks.onFailure({
                orderId,
                reason: "Payment was not completed. You can retry safely.",
              });
              return;
            }
            setPaymentMessageWithAnnounce("Payment was not completed. You can retry safely.", "assertive");
          });
        } catch {
          // Razorpay reported success but we couldn't confirm it. The money may have been taken,
          // so never invite a second payment here; the backend confirms it on its own.
          finalizeOnce(() => {
            if (callbacks.onPending) {
              callbacks.onPending({
                orderId,
                paymentState: "pending",
                orderUiState: "pending",
                checkoutState: "pending",
              });
              return;
            }
            setPaymentMessageWithAnnounce(
              "We're confirming your payment. Please don't place another order yet.",
              "polite"
            );
          });
        }
      },
    };

    const rzp = new window.Razorpay!(options);
    // Razorpay keeps its window open after a failed attempt so the customer can try another method.
    // Only report the failure once they close it; otherwise a successful second try would be missed.
    rzp.on("payment.failed", (failure: unknown) => {
      const description = (failure as { error?: { description?: unknown } } | null)?.error?.description;
      lastFailureReason =
        typeof description === "string" ? description : "Payment was not completed. You can retry safely.";
    });

    setPaymentMessageWithAnnounce("Opening payment...", "polite");
    rzp.open();
  }, [resetAttempt, setPaymentMessageWithAnnounce]);

   
  const runCheckout = useCallback(async (input?: CheckoutInput) => {
    if (checkoutInFlightRef.current) {
      setPaymentMessageWithAnnounce("Checkout is already in progress. Please wait.", "polite");
      return;
    }

    const shippingAddressId = input?.shippingAddressId?.trim();
    const selectedCartLineIds = (input?.selectedCartLineIds ?? []).map((id) => id.trim()).filter(Boolean);
    if (!shippingAddressId) {
      setPaymentMessageWithAnnounce("Select a shipping address first.", "assertive");
      return;
    }
    if (selectedCartLineIds.length === 0) {
      setPaymentMessageWithAnnounce("Select at least one bag item to checkout.", "assertive");
      return;
    }

    const paymentMode: "prepaid" | "cod" =
      input?.paymentMode === "cod" ? "cod" : "prepaid";

    setPaymentMessageWithAnnounce(null);
    checkoutInFlightRef.current = true;
    setPaymentLoading(true);
    setPaymentMessageWithAnnounce("Processing...", "polite");

    let requestStarted = false;
    try {
      const selection = JSON.stringify([shippingAddressId, [...selectedCartLineIds].sort(), paymentMode, input?.couponCode?.trim() ?? ""]);
      if (checkoutAttemptRef.current && checkoutAttemptRef.current.selection !== selection) {
        setPaymentMessageWithAnnounce("The previous checkout outcome is uncertain. Check your orders before changing your selection.", "assertive");
        checkoutInFlightRef.current = false;
        setPaymentLoading(false);
        return;
      }
      if (typeof globalThis.crypto?.randomUUID !== "function") {
        setPaymentMessageWithAnnounce("Open the store over HTTPS to continue checkout.", "assertive");
        resetAttempt();
        return;
      }
      if (paymentMode === "prepaid") await loadRazorpayScript();
      const activeAttempt = checkoutAttemptRef.current ??= {
        placeOrderKey: `checkout-place-${crypto.randomUUID()}`,
        selection,
        verifyKey: null,
      };
      requestStarted = true;
      const start = await fetchApiEnvelope<{
        checkoutMode?: "prepaid" | "cod";
        order: {
          orderId: string;
          paymentMethod?: string | null;
        };
        paymentIntent: RawPaymentIntent | null;
        holdSecondsLeft?: number | null;
        idempotency: { placeOrderKey: string; verifyKey?: string | null };
      }>("/api/checkout/place-order", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          shippingAddressId,
          selectedCartLineIds,
          idempotencyKey: activeAttempt.placeOrderKey,
          paymentMode,
          couponCode: input?.couponCode?.trim() || undefined,
        }),
      });
      if (start?.idempotency?.verifyKey) {
        activeAttempt.verifyKey = start.idempotency.verifyKey;
      }

      const orderId = start?.order?.orderId;
      if (!orderId) {
        setPaymentMessageWithAnnounce("Order creation failed. Please retry.", "assertive");
        resetAttempt();
        return;
      }

      if ((start?.checkoutMode ?? "").toLowerCase() === "cod") {
        const successPayload: CheckoutOutcomePayload = {
          orderId,
          paymentState: "cod",
          orderUiState: "processing",
          checkoutState: "cod",
        };
        resetAttempt();
        if (input?.onSuccess) {
          input.onSuccess(successPayload);
          return;
        }
        setPaymentMessageWithAnnounce("Order placed with Cash on Delivery.");
        return;
      }

      openPaymentWindow({
        orderId,
        rawIntent: start?.paymentIntent,
        verifyKey: activeAttempt.verifyKey,
        holdSecondsLeft: start?.holdSecondsLeft,
        callbacks: input ?? {},
      });
    } catch (e) {
      const definitelyRejected = e instanceof ApiEnvelopeError && e.status >= 400 && e.status < 500 &&
        ![408, 409, 429].includes(e.status);
      if (!requestStarted || definitelyRejected) {
        setPaymentMessageWithAnnounce(accountErrorMessage(e), "assertive");
        checkoutInFlightRef.current = false;
        setPaymentLoading(false);
        if (definitelyRejected) checkoutAttemptRef.current = null;
      } else {
        checkoutInFlightRef.current = false;
        setPaymentLoading(false);
        setPaymentMessageWithAnnounce("Checkout could not be confirmed. Check your orders or retry with the same selection.", "assertive");
      }
    }
  }, [accountErrorMessage, openPaymentWindow, resetAttempt, setPaymentMessageWithAnnounce]);

  /** Pays an existing unpaid order. Resolves to false when payment could not be opened. */
  const resumePayment = useCallback(async (orderId: string, callbacks: PaymentCallbacks): Promise<boolean> => {
    if (checkoutInFlightRef.current) return true;
    checkoutInFlightRef.current = true;
    setPaymentLoading(true);
    setPaymentMessageWithAnnounce(null);
    try {
      await loadRazorpayScript();
      const start = await fetchApiEnvelope<{
        paymentIntent: RawPaymentIntent | null;
        holdSecondsLeft?: number | null;
        idempotency?: { verifyKey?: string | null };
      }>("/api/checkout/pay-order", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ orderId }),
      });
      openPaymentWindow({
        orderId,
        rawIntent: start?.paymentIntent,
        verifyKey: start?.idempotency?.verifyKey,
        holdSecondsLeft: start?.holdSecondsLeft,
        callbacks,
      });
      return true;
    } catch (e) {
      setPaymentMessageWithAnnounce(
        e instanceof ApiEnvelopeError ? accountErrorMessage(e) : "The payment window could not open. Please try again.",
        "assertive"
      );
      resetAttempt();
      return false;
    }
  }, [accountErrorMessage, openPaymentWindow, resetAttempt, setPaymentMessageWithAnnounce]);

  const runTest = useCallback(async () => {
    setPaymentMessageWithAnnounce("Use checkout flow from /bag.");
  }, [setPaymentMessageWithAnnounce]);

  return { paymentMessage, paymentError, paymentLoading, runTest, runCheckout, resumePayment };
}
