import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

const fetchApiEnvelopeMock = vi.hoisted(() => vi.fn());
const pushMock = vi.hoisted(() => vi.fn());

vi.mock("@/lib/api-envelope", () => ({
  fetchApiEnvelope: (...args: unknown[]) => fetchApiEnvelopeMock(...args),
}));
vi.mock("next/navigation", () => ({ useRouter: () => ({ push: pushMock }) }));
vi.mock("@/domains/admin/orders/components/order-create-customer-card", () => ({
  OrderCreateCustomerCard: (props: {
    setSelectedCustomer: (customer: { userId: string }) => void;
    setSelectedAddressId: (id: string) => void;
  }) => (
    <button
      onClick={() => {
        props.setSelectedCustomer({ userId: "7" });
        props.setSelectedAddressId("70");
      }}
    >
      Pick customer
    </button>
  ),
}));
vi.mock("@/domains/admin/orders/components/order-create-line-items", () => ({
  OrderCreateLineItems: (props: { onAdd: (line: Record<string, string>) => void }) => (
    <button
      onClick={() =>
        props.onAdd({ key: "a", variantId: "5", quantity: "2", unitPricePaise: "1000" })
      }
    >
      Add line
    </button>
  ),
}));

import AdminCreateOrderPage from "./page";

function keyOfCall(call: number): string | null {
  const init = fetchApiEnvelopeMock.mock.calls[call]?.[1] as RequestInit;
  return new Headers(init.headers).get("Idempotency-Key");
}

async function openForm() {
  const user = userEvent.setup();
  const view = render(
    <QueryClientProvider client={new QueryClient()}>
      <AdminCreateOrderPage />
    </QueryClientProvider>
  );
  await user.click(screen.getByText("Pick customer"));
  await user.click(screen.getByText("Add line"));
  return { user, view };
}

it("sends the same key when an order is tried again, and a new one on the next visit", async () => {
  fetchApiEnvelopeMock.mockRejectedValueOnce(new Error("The request timed out"));
  fetchApiEnvelopeMock.mockResolvedValue({ placeOrderAdmin: [{ orderId: "99" }] });

  const { user, view } = await openForm();
  await user.click(screen.getByRole("button", { name: "Create order" }));
  await screen.findByText("The request timed out");
  await user.click(screen.getByRole("button", { name: "Create order" }));
  await vi.waitFor(() => expect(pushMock).toHaveBeenCalledWith("/imtheboss/orders/99"));

  expect(keyOfCall(0)).toBeTruthy();
  expect(keyOfCall(1)).toBe(keyOfCall(0));
  view.unmount();

  const next = await openForm();
  await next.user.click(screen.getByRole("button", { name: "Create order" }));
  await vi.waitFor(() => expect(fetchApiEnvelopeMock).toHaveBeenCalledTimes(3));
  expect(keyOfCall(2)).toBeTruthy();
  expect(keyOfCall(2)).not.toBe(keyOfCall(0));
});
