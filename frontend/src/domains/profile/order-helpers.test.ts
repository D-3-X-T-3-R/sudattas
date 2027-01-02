import { describe, expect, it } from "vitest";
import { latestDeliveredAtForOrder } from "./order-helpers";
import type { AccountOrderDetailPayload } from "./order-types";

const order = (fulfillmentState: string, statusName = "shipped", deliveredAt?: string) =>
  ({
    statusName,
    fulfillmentState,
    order: { orderDate: "2027-01-01T10:00:00Z" },
    shipments: [{ deliveredAt }],
  }) as unknown as AccountOrderDetailPayload;

describe("latestDeliveredAtForOrder", () => {
  it("does not count an order that is out for delivery as delivered", () => {
    expect(latestDeliveredAtForOrder(order("out_for_delivery"))).toBeNaN();
  });

  it("falls back to the order date when a delivered order has no delivery time", () => {
    const orderDate = Date.parse("2027-01-01T10:00:00Z");
    expect(latestDeliveredAtForOrder(order("delivered"))).toBe(orderDate);
    expect(latestDeliveredAtForOrder(order("not_shipped", "delivered"))).toBe(orderDate);
  });

  it("uses the real delivery time when there is one", () => {
    const at = "2027-01-04T10:00:00Z";
    expect(latestDeliveredAtForOrder(order("delivered", "delivered", at))).toBe(Date.parse(at));
  });
});
