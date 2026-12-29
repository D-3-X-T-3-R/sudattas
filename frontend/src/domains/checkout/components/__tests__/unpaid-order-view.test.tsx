import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ fetchApiEnvelope: vi.fn(), push: vi.fn(), resumePayment: vi.fn(), showToast: vi.fn() }));

vi.mock("next/navigation", () => ({ useRouter: () => ({ push: mocks.push }) }));
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: mocks.showToast }) }));
vi.mock("@/lib/api-envelope", () => ({ fetchApiEnvelope: mocks.fetchApiEnvelope }));
vi.mock("@/hooks/use-razorpay-checkout", () => ({
  useRazorpayCheckout: () => ({ paymentMessage: null, paymentError: false, paymentLoading: false, resumePayment: mocks.resumePayment }),
}));

import { UnpaidOrderView } from "@/domains/checkout/components/unpaid-order-view";
import { CART_CHANGED_EVENT } from "@/lib/cart-events";

const bagChanged = vi.fn();
const reply = (state: string, secondsLeft = 0) => ({ state, secondsLeft });

describe("unpaid order page", () => {
  beforeEach(() => {
    Object.values(mocks).forEach((mock) => mock.mockReset());
    bagChanged.mockReset();
    window.addEventListener(CART_CHANGED_EVENT, bagChanged);
  });
  afterEach(() => {
    window.removeEventListener(CART_CHANGED_EVENT, bagChanged);
    vi.useRealTimers();
  });

  it("offers to pay the held order and refreshes the bag count", async () => {
    mocks.fetchApiEnvelope.mockResolvedValue(reply("payable", 1380));
    mocks.resumePayment.mockResolvedValue(true);
    render(<UnpaidOrderView orderId="327" reason="Card declined" />);
    expect(await screen.findByText(/another 23 minutes/)).toBeInTheDocument();
    expect(screen.getByText("Unpaid order 327")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Card declined");
    expect(bagChanged).toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Pay now" }));
    expect(mocks.resumePayment).toHaveBeenCalledWith("327", expect.any(Object));
  });

  it("cancels the order and returns to the bag", async () => {
    mocks.fetchApiEnvelope.mockResolvedValue(reply("payable", 600));
    render(<UnpaidOrderView orderId="327" />);
    await screen.findByText(/another 10 minutes/);
    bagChanged.mockReset();
    await userEvent.click(screen.getByRole("button", { name: "Cancel order" }));
    await waitFor(() => expect(mocks.push).toHaveBeenCalledWith("/bag"));
    expect(mocks.fetchApiEnvelope).toHaveBeenCalledWith("/api/account/orders/327/cancel", { method: "POST" });
    expect(bagChanged).toHaveBeenCalled();
  });

  it("keeps the customer here if cancelling fails", async () => {
    mocks.fetchApiEnvelope.mockResolvedValueOnce(reply("payable", 600)).mockRejectedValueOnce(new Error("no")).mockResolvedValue(reply("payable", 600));
    render(<UnpaidOrderView orderId="327" />);
    await screen.findByText(/another 10 minutes/);
    await userEvent.click(screen.getByRole("button", { name: "Cancel order" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("couldn't cancel");
    expect(mocks.push).not.toHaveBeenCalled();
  });

  it("stops offering payment when the hold runs out", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    mocks.fetchApiEnvelope.mockResolvedValueOnce(reply("payable", 40)).mockResolvedValue(reply("released"));
    render(<UnpaidOrderView orderId="327" />);
    await screen.findByRole("button", { name: "Pay now" });
    await act(async () => { await vi.advanceTimersByTimeAsync(45_000); });
    expect(await screen.findByText("The hold on your items has ended")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pay now" })).toBeNull();
    bagChanged.mockReset();
    await act(async () => { await vi.advanceTimersByTimeAsync(80_000); });
    expect(bagChanged).toHaveBeenCalled();
  });

  it.each(["confirming", "needs_review", "paid", "unavailable"])("never offers payment when %s", async (state) => {
    mocks.fetchApiEnvelope.mockResolvedValue(reply(state));
    render(<UnpaidOrderView orderId="327" />);
    expect(await screen.findByRole("link", { name: "View orders" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pay now" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Cancel order" })).toBeNull();
  });

  it("can retry when the order can't be checked", async () => {
    mocks.fetchApiEnvelope.mockRejectedValueOnce(new Error("offline")).mockResolvedValue(reply("payable", 600));
    render(<UnpaidOrderView orderId="327" />);
    await userEvent.click(await screen.findByRole("button", { name: "Try again" }));
    expect(await screen.findByText(/another 10 minutes/)).toBeInTheDocument();
  });
});
