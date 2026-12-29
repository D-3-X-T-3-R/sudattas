import { describe, expect, it } from "vitest";
import { formatHoldTime, holdSecondsLeft, pickCheckoutPaymentIntent, resolveUnpaidOrder } from "@/lib/unpaid-order";
import { normalizePaymentState } from "@/lib/order-state";

const now = Date.parse("2026-12-29T08:00:00Z");
const order = { statusName: "pending", paymentMethod: "prepaid" };
const intent = (status: string, expiresAt = "2026-12-29 08:20:00 UTC") => ({ status, expiresAt });

describe("unpaid order rules", () => {
  it("reads backend and ISO times", () => {
    expect(holdSecondsLeft("2026-12-29 08:30:00 UTC", now)).toBe(1800);
    expect(holdSecondsLeft("2026-12-29 08:30:00.500 UTC", now)).toBe(1800);
    expect(holdSecondsLeft("2026-12-29T08:30:00Z", now)).toBe(1800);
    expect(holdSecondsLeft("2026-12-29 07:00:00 UTC", now)).toBe(0);
    expect(holdSecondsLeft("nonsense", now)).toBeNull();
    expect(holdSecondsLeft(null, now)).toBeNull();
  });

  it("is payable only while the hold is running", () => {
    expect(resolveUnpaidOrder(order, [intent("pending")], now)).toEqual({
      state: "payable",
      secondsLeft: 1200,
      payableUntil: "2026-12-29T08:20:00.000Z",
    });
    expect(resolveUnpaidOrder(order, [intent("pending", "2026-12-29 08:00:10 UTC")], now).state).toBe("released");
    expect(resolveUnpaidOrder(order, [intent("pending", "")], now).state).toBe("released");
  });

  it.each([
    ["pending", "clientverified", "confirming"],
    ["pending", "client_verified", "confirming"],
    ["cancelled", "needsreview", "needs_review"],
    ["cancelled", "needs_review", "needs_review"],
    ["confirmed", "processed", "paid"],
    ["cancelled", "processed", "unavailable"],
    ["cancelled", "failed", "released"],
    ["cancelled", "pending", "released"],
    ["partially_cancelled", "pending", "unavailable"],
  ])("order %s with a %s payment is %s", (statusName, status, expected) => {
    expect(resolveUnpaidOrder({ ...order, statusName }, [intent(status)], now).state).toBe(expected);
  });

  it("never offers payment for cash on delivery or without a payment", () => {
    expect(resolveUnpaidOrder({ ...order, paymentMethod: "cod" }, [intent("pending")], now).state).toBe("unavailable");
    expect(resolveUnpaidOrder(order, [], now).state).toBe("unavailable");
  });

  it("picks the newest active payment for the order", () => {
    const row = (intentId: string, status: string, orderId = "1") => ({
      intentId, status, orderId, razorpayOrderId: `order_${intentId}`, amountPaise: "100",
    });
    expect(pickCheckoutPaymentIntent("1", [row("9", "failed"), row("2", "pending"), row("10", "pending", "2")])?.intentId).toBe("2");
    expect(pickCheckoutPaymentIntent("1", [])).toBeNull();
  });

  it("words the time left", () => {
    expect([20, 61, 1800, 86_400].map(formatHoldTime)).toEqual(["1 minute", "2 minutes", "30 minutes", "about 24 hours"]);
  });

  it("recognises a payment under review in both spellings", () => {
    expect([normalizePaymentState("needsreview"), normalizePaymentState("needs_review")]).toEqual(["needs_review", "needs_review"]);
  });
});
