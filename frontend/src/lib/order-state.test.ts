import { describe, expect, it } from "vitest";
import { deriveShipmentState } from "./order-state";

const state = (status: string, shiprocketStatusId?: string, shiprocketStatusLabel?: string) =>
  deriveShipmentState([{ status, shiprocketStatusId, shiprocketStatusLabel }]);

describe("deriveShipmentState", () => {
  it.each([
    ["awb_assigned", "1", "AWB ASSIGNED", "pending"],
    ["pickup_scheduled", "15", "PICKUP RESCHEDULED", "pending"],
    ["pickup_scheduled", "16", "CANCELLATION REQUESTED", "pending"],
    ["picked_up", "42", "PICKED UP", "in_transit"],
    ["in_transit", "38", "REACHED AT DESTINATION HUB", "in_transit"],
    ["in_transit", "56", "REACHED OVERSEAS WAREHOUSE", "in_transit"],
    ["delayed", "22", "DELAYED", "in_transit"],
    ["failed", "21", "UNDELIVERED", "in_transit"],
    ["out_for_delivery", "17", "OUT FOR DELIVERY", "out_for_delivery"],
    ["delivered", "7", "DELIVERED", "delivered"],
    ["failed", "77", "ISSUE RELATED TO THE RECIPIENT", "issue"],
    ["failed", "23", "PARTIAL DELIVERED", "issue"],
    ["failed", "45", "CANCELLED BEFORE DISPATCH", "issue"],
    ["rto_initiated", "41", "RTO OFD", "issue"],
    ["rto_delivered", "10", "RTO DELIVERED", "issue"],
    ["cancelled", "8", "CANCELLED", "issue"],
    ["lost", "12", "LOST", "issue"],
  ])("%s (%s, %s) is %s", (status, id, label, expected) => {
    expect(state(status, id, label)).toBe(expected);
  });

  it("does not read the courier's wording", () => {
    expect(state("picked_up", "999", "RTO cancelled, undelivered")).toBe("in_transit");
    expect(state("rto_delivered")).toBe("issue");
  });

  it("handles missing and unknown states", () => {
    expect(deriveShipmentState([])).toBe("not_shipped");
    expect(deriveShipmentState([{}])).toBe("pending");
    expect(state("something_new")).toBe("pending");
  });

  it("shows the most important state of several shipments", () => {
    const all = (...statuses: string[]) => deriveShipmentState(statuses.map((status) => ({ status })));
    expect(all("pending", "in_transit")).toBe("in_transit");
    expect(all("in_transit", "cancelled")).toBe("issue");
    expect(all("cancelled", "delivered")).toBe("delivered");
  });
});
