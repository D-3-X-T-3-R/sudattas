import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ fetchApiEnvelope: vi.fn() }));

vi.mock("@/components/ui/live-announcer", () => ({ useLiveAnnouncer: () => ({ announce: vi.fn() }) }));
vi.mock("@/lib/api-envelope", () => {
  class ApiEnvelopeError extends Error {}
  return { ApiEnvelopeError, fetchApiEnvelope: mocks.fetchApiEnvelope };
});

import { ApiEnvelopeError } from "@/lib/api-envelope";
import { useRazorpayCheckout } from "@/hooks/use-razorpay-checkout";

type Options = {
  order_id: string;
  timeout?: number;
  modal: { ondismiss: () => void };
  handler: (response: Record<string, string>) => Promise<void>;
};
let options: Options;
let failAttempt: (failure: unknown) => void;
const open = vi.fn();
const paid = { razorpay_payment_id: "pay_1", razorpay_order_id: "order_1", razorpay_signature: "sig" };
const payOrderReply = {
  paymentIntent: { razorpayOrderId: "order_1", razorpayKeyId: "key", orderId: "327", amountPaise: "100", currency: "INR" },
  holdSecondsLeft: 900,
  idempotency: { verifyKey: "v1" },
};

describe("paying an existing order", () => {
  beforeEach(() => {
    open.mockReset();
    mocks.fetchApiEnvelope.mockReset().mockResolvedValueOnce(payOrderReply);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    (window as any).Razorpay = function (value: Options) {
      options = value;
      return { open, on: (_: string, handler: typeof failAttempt) => { failAttempt = handler; } };
    };
  });

  async function start() {
    const callbacks = { onSuccess: vi.fn(), onPending: vi.fn(), onFailure: vi.fn() };
    const { result } = renderHook(() => useRazorpayCheckout());
    await act(async () => { await result.current.resumePayment("327", callbacks); });
    return { callbacks, result };
  }

  it("opens the same Razorpay order and closes it when the hold ends", async () => {
    await start();
    expect(mocks.fetchApiEnvelope).toHaveBeenCalledTimes(1);
    expect(mocks.fetchApiEnvelope.mock.calls[0][0]).toBe("/api/checkout/pay-order");
    expect(options.order_id).toBe("order_1");
    expect(options.timeout).toBe(900);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("counts a successful second try after a declined first one", async () => {
    const { callbacks } = await start();
    failAttempt({ error: { description: "Card declined" } });
    expect(callbacks.onFailure).not.toHaveBeenCalled();
    mocks.fetchApiEnvelope.mockResolvedValueOnce({ verified: true, paymentState: "paid", orderUiState: "processing" });
    await act(async () => { await options.handler(paid); });
    expect(callbacks.onSuccess).toHaveBeenCalledTimes(1);
    expect(callbacks.onFailure).not.toHaveBeenCalled();
  });

  it("reports why it failed once the window is closed, and lets the customer try again", async () => {
    const { callbacks, result } = await start();
    failAttempt({ error: { description: "Card declined" } });
    act(() => options.modal.ondismiss());
    expect(callbacks.onFailure).toHaveBeenCalledWith({ orderId: "327", reason: "Card declined" });
    expect(result.current.paymentLoading).toBe(false);
  });

  it("treats an unconfirmed payment as pending, never as failed", async () => {
    const { callbacks } = await start();
    mocks.fetchApiEnvelope.mockRejectedValueOnce(new Error("offline"));
    await act(async () => { await options.handler(paid); });
    expect(callbacks.onPending).toHaveBeenCalledTimes(1);
    expect(callbacks.onFailure).not.toHaveBeenCalled();
  });

  it("shows why payment can't be opened", async () => {
    mocks.fetchApiEnvelope.mockReset().mockRejectedValueOnce(new (ApiEnvelopeError as unknown as new (m: string) => Error)("The hold has ended."));
    const { result } = await start();
    expect(result.current.paymentMessage).toBe("The hold has ended.");
    expect(result.current.paymentLoading).toBe(false);
    expect(open).not.toHaveBeenCalled();
  });
});
