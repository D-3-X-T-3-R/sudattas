import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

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

beforeEach(() => {
  fetchApiEnvelopeMock.mockReset();
  pushMock.mockReset();
});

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

describe("an order above a product's limit", () => {
  const sentOrder = (call: number) =>
    JSON.parse((fetchApiEnvelopeMock.mock.calls[call][1] as RequestInit).body as string).variables.input;

  async function orderTooMany() {
    fetchApiEnvelopeMock.mockRejectedValueOnce(new Error("Ivory Silk Saree is limited to 1 per order"));
    fetchApiEnvelopeMock.mockResolvedValue({ placeOrderAdmin: [{ orderId: "99" }] });
    const { user } = await openForm();
    await user.click(screen.getByRole("button", { name: "Create order" }));
    return { user, warning: await screen.findByRole("dialog") };
  }

  it("is placed only after the admin confirms the warning", async () => {
    const { user, warning } = await orderTooMany();
    expect(warning).toHaveTextContent("Ivory Silk Saree is limited to 1 per order");
    expect(fetchApiEnvelopeMock).toHaveBeenCalledTimes(1);
    expect(sentOrder(0).allowOverLimit).toBeUndefined();

    await user.click(within(warning).getByRole("button", { name: "Place order anyway" }));
    await waitFor(() => expect(pushMock).toHaveBeenCalledWith("/imtheboss/orders/99"));
    expect(sentOrder(1)).toEqual({ ...sentOrder(0), allowOverLimit: true });
    expect(keyOfCall(1)).toBe(keyOfCall(0));
  });

  it("is not placed when the admin goes back, and is checked again next time", async () => {
    const { user, warning } = await orderTooMany();
    await user.click(within(warning).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(fetchApiEnvelopeMock).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Create order" }));
    await waitFor(() => expect(fetchApiEnvelopeMock).toHaveBeenCalledTimes(2));
    expect(sentOrder(1).allowOverLimit).toBeUndefined();
  });

  it("shows any other problem without offering to go ahead", async () => {
    fetchApiEnvelopeMock.mockRejectedValueOnce(new Error("Not enough stock"));
    const { user } = await openForm();
    await user.click(screen.getByRole("button", { name: "Create order" }));
    expect(await screen.findByText("Not enough stock")).toBeVisible();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
