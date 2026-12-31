import type { ComponentProps } from "react";
import { render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { OrderSummaryPanel } from "@/domains/bag/components/order-summary-panel";
import { useShippingEstimate } from "@/domains/bag/hooks/use-shipping-estimate";
import { fetchApiEnvelope } from "@/lib/api-envelope";

vi.mock("@/lib/api-envelope", () => ({ fetchApiEnvelope: vi.fn() }));

const noop = () => {};

function show(props: Partial<ComponentProps<typeof OrderSummaryPanel>>) {
  render(
    <OrderSummaryPanel
      checkoutRef={null} cartSubtotal={1500} cartCount={1} shippingAmount={0} shippingQuoted shippingLoading={false}
      couponInput="" onCouponInputChange={noop} onApplyCoupon={noop} onRemoveCoupon={noop} onCheckout={noop} onlinePayment onPayOnline={noop}
      {...props}
    >
      <div />
    </OrderSummaryPanel>
  );
}

describe("shipping in the order summary", () => {
  it("says Free instead of a zero amount", () => {
    show({});
    expect(screen.getByText("Free")).toBeInTheDocument();
    expect(screen.queryByText(/₹0/)).toBeNull();
  });

  it("does not promise free shipping before it is known", () => {
    show({ shippingQuoted: false, shippingNote: "Select address to calculate shipping." });
    expect(screen.queryByText("Free")).toBeNull();
    expect(screen.getByText("—")).toBeInTheDocument();
  });

  it("shows a real charge, and nothing final while calculating", () => {
    show({ shippingAmount: 80 });
    expect(screen.getByText(/^₹\s?80\.00$/)).toBeInTheDocument();
    show({ shippingLoading: true });
    expect(screen.getByText("Calculating...")).toBeInTheDocument();
    expect(screen.queryByText("Free")).toBeNull();
  });
});

describe("useShippingEstimate", () => {
  afterEach(() => vi.clearAllMocks());
  const selectedLineIds = new Set(["1"]);
  const params = {
    status: "authenticated", selectedAddressId: "5" as string | null, cartLinesLength: 1, selectedLineIds,
    appliedCouponCode: null, selectedSubtotal: 1500, cartSignature: "1", setCouponMessage: noop, setDiscountAmount: noop,
  };
  const quote = { shippingAmountPaise: "0", itemSubtotalPaise: "150000", orderTotalPaise: "150000", quoteAvailable: true };

  it("marks shipping as quoted only after a real quote", async () => {
    vi.mocked(fetchApiEnvelope).mockResolvedValue(quote);
    const { result, rerender } = renderHook((p: typeof params) => useShippingEstimate(p), { initialProps: params });
    expect(result.current.shippingQuoted).toBe(false);
    await waitFor(() => expect(result.current.shippingQuoted).toBe(true));
    rerender({ ...params, selectedAddressId: null });
    await waitFor(() => expect(result.current.shippingQuoted).toBe(false));
  });

  it("does not treat a failed quote as free", async () => {
    vi.mocked(fetchApiEnvelope).mockRejectedValue(new Error("down"));
    const { result } = renderHook(() => useShippingEstimate(params));
    await waitFor(() => expect(result.current.shippingError).toBe(true));
    expect(result.current.shippingQuoted).toBe(false);
  });
});
