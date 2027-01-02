import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ userId: vi.fn(), gql: vi.fn() }));

vi.mock("@/lib/server-session-auth", () => ({
  apiError: (message: string, status: number, errorCode: string) =>
    Response.json({ ok: false, data: null, errorCode, message }, { status }),
  graphqlErrorToApiStatus: (errors: Array<{ message: string }>) => ({ status: 400, message: errors[0].message }),
  requireAuthenticatedCustomerUserId: mocks.userId,
  callGraphqlAsCustomer: mocks.gql,
}));

import { GET, POST } from "@/app/api/checkout/pay-order/route";

const inMinutes = (minutes: number) =>
  new Date(Date.now() + minutes * 60_000).toISOString().replace("T", " ").replace(/\.\d+Z$/, " UTC");

function backend({ statusName = "pending", status = "pending", minutes = 20, userId = "44", found = true } = {}) {
  mocks.gql.mockImplementation(async (_user: string, query: string) => {
    if (query.includes("searchOrderStatus")) return { data: { searchOrderStatus: [{ statusId: "1", statusName }] } };
    if (query.includes("searchOrder")) {
      return { data: { searchOrder: found ? [{ orderId: "327", userId, statusId: "1", paymentMethod: "prepaid" }] : [] } };
    }
    return {
      data: {
        getPaymentIntent: [{
          intentId: "5", razorpayOrderId: "order_abc", razorpayKeyId: "key", orderId: "327",
          amountPaise: "150000", currency: "INR", status, expiresAt: inMinutes(minutes),
        }],
      },
    };
  });
}

const pay = (orderId: unknown = "327") =>
  POST(new Request("http://localhost/api/checkout/pay-order", { method: "POST", body: JSON.stringify({ orderId }) }));

describe("pay-order", () => {
  beforeEach(() => {
    mocks.userId.mockReset().mockResolvedValue("44");
    mocks.gql.mockReset();
  });

  it("reopens the same Razorpay order with the time left, without changing anything", async () => {
    backend();
    const response = await pay();
    const { data } = await response.json();
    expect(response.status).toBe(200);
    expect(data.paymentIntent.razorpayOrderId).toBe("order_abc");
    expect(data.holdSecondsLeft).toBeGreaterThan(1190);
    expect(data.holdSecondsLeft).toBeLessThanOrEqual(1200);
    expect(mocks.gql.mock.calls.every(([, query]) => !String(query).trim().startsWith("mutation"))).toBe(true);
  });

  it.each([
    [{ minutes: -1 }, "hold on this order has ended"],
    [{ statusName: "cancelled", status: "failed" }, "hold on this order has ended"],
    [{ status: "clientverified" }, "don't pay again"],
    [{ status: "needsreview" }, "don't pay again"],
    [{ statusName: "confirmed", status: "processed" }, "already paid"],
  ])("refuses to take payment when %o", async (state, message) => {
    backend(state);
    const response = await pay();
    expect(response.status).toBe(409);
    expect((await response.json()).message).toContain(message);
  });

  it("hides orders that are missing or belong to someone else", async () => {
    backend({ found: false });
    expect((await pay()).status).toBe(404);
    backend({ userId: "45" });
    expect((await pay()).status).toBe(404);
  });

  it("needs a signed-in customer and an order", async () => {
    expect((await pay("")).status).toBe(400);
    mocks.userId.mockResolvedValue(null);
    expect((await pay()).status).toBe(401);
    expect(mocks.gql).not.toHaveBeenCalled();
  });

  it("reports the state of the hold", async () => {
    backend({ minutes: -5 });
    const response = await GET(new Request("http://localhost/api/checkout/pay-order?orderId=327"));
    expect((await response.json()).data).toEqual({ orderId: "327", state: "released", secondsLeft: 0, payableUntil: null });
  });
});
