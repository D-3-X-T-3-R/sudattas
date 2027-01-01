// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { OrderTracking } from "./order-tracking";

afterEach(cleanup);

/** The dot beside the latest step; its colour is the only sign of whether the step is finished. */
function latestDot(fulfillmentState: string, ...labels: string[]) {
  const events = labels.map((activity, index) => ({ activity, date: `2027-01-0${index + 1} 10:00:00` }));
  render(
    <OrderTracking
      fulfillmentState={fulfillmentState}
      trackingEventsJson={JSON.stringify(events)}
      awbCode={undefined}
      note={null}
      refreshing={false}
      onRefresh={() => {}}
    />
  );
  const items = screen.getAllByRole("listitem");
  const dots = items.map((item) => item.querySelector("span[aria-hidden]")!.className);
  return { first: dots[0], latest: dots.at(-1) };
}

describe("OrderTracking", () => {
  it.each([
    ["out_for_delivery", "Out for delivery"],
    ["in_transit", "Undelivered"],
    ["in_transit", "Reached delivery hub"],
  ])("keeps the latest step open while the order is %s (%s)", (state, label) => {
    const { first, latest } = latestDot(state, "Picked up", label);
    expect(latest).not.toBe(first);
  });

  it("finishes the timeline once the order is delivered", () => {
    const { first, latest } = latestDot("delivered", "Picked up", "Shipment handed to consignee");
    expect(latest).toBe(first);
  });
});
