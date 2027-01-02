import { describe, expect, it } from "vitest";
import { filterStatusesForTransition } from "./order-status-transitions";

const ALL = [
  "active_sale",
  "pending",
  "confirmed",
  "processing",
  "shipped",
  "delivered",
  "cancelled",
  "partially_cancelled",
  "cancel_pending_logistics",
  "refunded",
  "needs_review",
].map((statusName, index) => ({ statusId: String(index + 1), statusName }));

const offered = (current: string) =>
  filterStatusesForTransition(ALL, current).map((status) => status.statusName);

describe("order status dropdown", () => {
  it("lets a new, unpaid order only be sent to review", () => {
    expect(offered("active_sale")).toEqual(["active_sale", "needs_review"]);
    expect(offered("pending")).toEqual(["pending", "needs_review"]);
  });

  it("knows partly cancelled orders", () => {
    expect(offered("partially_cancelled")).toEqual(["processing", "shipped", "partially_cancelled"]);
  });

  it.each(ALL.map((status) => status.statusName))("never offers a cancel or refund from %s", (current) => {
    const others = offered(current).filter((name) => name !== current);
    for (const name of ["cancelled", "partially_cancelled", "cancel_pending_logistics", "refunded", "confirmed"]) {
      expect(others).not.toContain(name);
    }
  });

  it("offers no change from a status it does not know", () => {
    const statuses = [...ALL, { statusId: "99", statusName: "on_hold" }];
    expect(filterStatusesForTransition(statuses, "on_hold")).toEqual([{ statusId: "99", statusName: "on_hold" }]);
  });
});
