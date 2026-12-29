import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import ProfilePage from "@/app/profile/page";
import { LiveAnnouncerProvider } from "@/components/ui/live-announcer";

/* eslint-disable max-lines-per-function */

const useSessionMock = vi.fn();
const fetchApiEnvelopeMock = vi.fn();

vi.mock("next-auth/react", () => ({
  useSession: () => useSessionMock(),
  signOut: vi.fn(),
}));

vi.mock("next/navigation", () => ({ useRouter: () => ({ push: vi.fn() }) }));

vi.mock("@/components/site-header", () => ({
  SiteHeader: () => <div>SiteHeader</div>,
}));

vi.mock("@/context/storefront-login-context", () => ({
  useStorefrontLogin: () => ({ openLogin: vi.fn() }),
}));

vi.mock("@/lib/api-envelope", () => ({
  fetchApiEnvelope: (...args: unknown[]) => fetchApiEnvelopeMock(...args),
}));

describe("ProfilePage", () => {
  beforeEach(() => {
    fetchApiEnvelopeMock.mockReset();
    useSessionMock.mockReturnValue({
      status: "authenticated",
      data: { user: { name: "Test User", email: "test@example.com" } },
    });
  });

  const baseProfile = {
    userId: "1",
    email: "test@example.com",
    fullName: "Test User",
    createDate: "2026-01-01T00:00:00Z",
  };

  const baseOrder = {
    orderId: "7001",
    userId: "1",
    orderDate: new Date(Date.now() - 2 * 24 * 60 * 60 * 1000).toISOString(),
    totalAmountPaise: "150000",
    totalAmountFormatted: "₹1500.00",
    statusId: "6",
    statusName: "delivered",
    paymentMethod: "prepaid",
    cancelWindowHours: 12,
    returnWindowDays: 7,
  };

  function makeOrderDetailPayload(overrides?: {
    paymentMethod?: string;
    deliveredAt?: string | null;
    returnWindowDays?: number;
    returnRequests?: Array<{
      returnId: string;
      orderId: string;
      userId: string;
      status: string;
      reason: string;
      createdAt: string;
      receivedAt?: string | null;
      refundAttemptId?: string | null;
      items: Array<{
        returnId: string;
        orderDetailId: string;
        quantity: string;
        refundAmountMinor: string;
        status: string;
      }>;
    }>;
  }) {
    return {
      order: {
        ...baseOrder,
        paymentMethod: overrides?.paymentMethod ?? "prepaid",
        orderDetails: [
          {
            orderDetailId: "501",
            variantId: "11",
            quantity: "1",
            pricePaise: "150000",
            lineTotalMinor: "150000",
            itemStatus: "active",
            cancelledAt: null,
            priceFormatted: "₹1500.00",
            productDetails: [
              {
                productId: "91",
                name: "Test Saree",
                formatted: "Rich weave",
                images: [],
              },
            ],
          },
        ],
      },
      statusName: "delivered",
      refundSettlementStatus: null,
      paymentIntents: [],
      shipments: [
        {
          shipmentId: "301",
          status: "delivered",
          carrier: "Test",
          awbCode: "AWB301",
          createdAt: new Date(Date.now() - 36 * 60 * 60 * 1000).toISOString(),
          deliveredAt:
            overrides?.deliveredAt ??
            new Date(Date.now() - 24 * 60 * 60 * 1000).toISOString(),
          trackingEventsJson: null,
          shiprocketStatusId: "7",
          shiprocketStatusLabel: "Delivered",
        },
      ],
      events: [],
      fulfillmentState: "delivered",
      paymentState: "paid",
      returnWindowDays: overrides?.returnWindowDays ?? 7,
      returnRequests: overrides?.returnRequests ?? [],
      refundSummary: {
        itemRefundMinor: 0,
        shippingRefundMinor: 0,
        totalRefundMinor: 0,
        totalRefundFormatted: "₹0.00",
        itemRefundFormatted: "₹0.00",
        shippingRefundFormatted: "₹0.00",
      },
    };
  }

  async function renderOrdersWithDetail(detailPayload: object, orderOverrides?: Partial<typeof baseOrder>) {
    const user = userEvent.setup();
    fetchApiEnvelopeMock
      .mockResolvedValueOnce(baseProfile)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([{ ...baseOrder, ...orderOverrides }])
      .mockResolvedValueOnce(detailPayload);

    const view = render(
      <LiveAnnouncerProvider>
        <ProfilePage />
      </LiveAnnouncerProvider>
    );

    await waitFor(() => {
      expect(screen.getByText("Test User")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: /^orders$/i }));
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Orders" })).toBeInTheDocument();
    });
    return view;
  }

  it("submits address form and persists via /api/account/addresses", async () => {
    const user = userEvent.setup();
    fetchApiEnvelopeMock
      .mockResolvedValueOnce({
        userId: "1",
        email: "test@example.com",
        fullName: "Test User",
        createDate: "2026-01-01T00:00:00Z",
      })
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce({ shippingAddressId: "addr-1" })
      .mockResolvedValueOnce({
        userId: "1",
        email: "test@example.com",
        fullName: "Test User",
        createDate: "2026-01-01T00:00:00Z",
      })
      .mockResolvedValueOnce([
        {
          shippingAddressId: "addr-1",
          country: "India",
          stateRegion: "Karnataka",
          city: "Bengaluru",
          postalCode: "560001",
          road: "MG Road",
          apartmentNoOrName: "Test Apt",
        },
      ])
      .mockResolvedValueOnce([]);

    render(
      <LiveAnnouncerProvider>
        <ProfilePage />
      </LiveAnnouncerProvider>
    );

    await waitFor(() => {
      expect(screen.getByText("Test User")).toBeInTheDocument();
    });

    await user.click(screen.getByRole("button", { name: /^addresses$/i }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Addresses" })).toBeInTheDocument();
    });

    expect(screen.queryByLabelText("Recipient name")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add address" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    fireEvent.input(screen.getByLabelText("Recipient name"), { target: { value: "Test User" } });
    fireEvent.input(screen.getByLabelText("Phone number"), { target: { value: "9876543210" } });
    fireEvent.input(screen.getByLabelText("Road / street"), { target: { value: "MG Road" } });
    fireEvent.input(screen.getByLabelText("Apartment / house (optional)"), { target: { value: "Test Apt" } });
    await user.selectOptions(screen.getByLabelText("State / region"), "Karnataka");
    await user.selectOptions(screen.getByLabelText("City"), "Bengaluru");
    fireEvent.input(screen.getByLabelText("Pincode"), { target: { value: "560001" } });
    await user.click(screen.getByRole("button", { name: "Save address" }));

    await waitFor(() =>
      expect(fetchApiEnvelopeMock).toHaveBeenCalledWith(
        "/api/account/addresses",
        expect.objectContaining({ method: "POST" })
      )
    );
  });

  it("asks before removing an address", async () => {
    const user = userEvent.setup();
    const address = {
      shippingAddressId: "44", isDefault: true, recipientName: "Asha Sen", phoneNumber: "9876543210",
      country: "India", stateRegion: "West Bengal", city: "Kolkata", postalCode: "700001", road: "12 Park Street",
    };
    fetchApiEnvelopeMock.mockImplementation(async (url: string) =>
      url === "/api/account/profile" ? baseProfile : url === "/api/account/addresses" ? [address] : []
    );
    const deletes = () => fetchApiEnvelopeMock.mock.calls.filter(([, init]) => init?.method === "DELETE");
    render(<LiveAnnouncerProvider><ProfilePage /></LiveAnnouncerProvider>);
    await user.click(await screen.findByRole("button", { name: "Addresses" }));

    await user.click(await screen.findByRole("button", { name: "Remove" }));
    expect(screen.getByRole("dialog", { name: "Remove this address?" })).toHaveTextContent("12 Park Street");
    await user.click(screen.getByRole("button", { name: "Keep it" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(deletes()).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Remove" }));
    await user.click(screen.getByRole("button", { name: "Yes, remove address" }));
    await waitFor(() => expect(deletes()).toHaveLength(1));
    expect(JSON.stringify(deletes()[0])).toContain("44");
  });

  it("edits and saves profile fields via /api/account/profile", async () => {
    const user = userEvent.setup();
    fetchApiEnvelopeMock
      .mockResolvedValueOnce({ ...baseProfile, phone: null })
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce({
        userId: "1",
        firstName: "Sougata",
        lastName: "Bhattacharjee",
        gender: "male",
        dateOfBirth: "1994-07-05",
        phone: "9876543210",
      })
      .mockResolvedValueOnce({
        ...baseProfile,
        firstName: "Sougata",
        lastName: "Bhattacharjee",
        gender: "male",
        dateOfBirth: "1994-07-05",
        phone: "9876543210",
      })
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([]);

    render(
      <LiveAnnouncerProvider>
        <ProfilePage />
      </LiveAnnouncerProvider>
    );

    await waitFor(() => {
      expect(screen.getByText("Test User")).toBeInTheDocument();
    });

    await user.type(screen.getByLabelText(/first name/i), "Sougata");
    await user.type(screen.getByLabelText(/last name/i), "Bhattacharjee");
    await user.type(screen.getByLabelText(/mobile number/i), "9876543210");
    await user.click(screen.getByLabelText("male"));
    fireEvent.input(screen.getByLabelText(/date of birth/i), { target: { value: "1994-07-05" } });

    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(fetchApiEnvelopeMock).toHaveBeenCalledWith(
        "/api/account/profile",
        expect.objectContaining({
          method: "PATCH",
          body: JSON.stringify({
            input: {
              firstName: "Sougata",
              lastName: "Bhattacharjee",
              gender: "male",
              dateOfBirth: "1994-07-05",
              phoneNumber: "9876543210",
            },
          }),
        })
      )
    );

    await waitFor(() => {
      expect(screen.getByText("Profile updated successfully.")).toBeInTheDocument();
    });
  });

  function unpaidDetail(payableUntil: string | null) {
    return {
      ...makeOrderDetailPayload(),
      statusName: "pending",
      shipments: [],
      fulfillmentState: "not_shipped",
      awaitingPayment: { payableUntil },
    };
  }
  const unpaidOrder = { statusName: "pending", orderDate: new Date().toISOString() };

  it("lets the customer pay or cancel a whole unpaid order", async () => {
    const user = userEvent.setup();
    await renderOrdersWithDetail(unpaidDetail(new Date(Date.now() + 20 * 60_000).toISOString()), unpaidOrder);
    expect(await screen.findByRole("button", { name: "Pay now" })).toBeEnabled();
    expect(screen.getByText("Awaiting payment")).toBeInTheDocument();
    expect(screen.getByText(/holding this order until/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel item" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel order" }));
    expect(screen.getByText(/puts the items back in your bag/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Yes, cancel order" }));
    await waitFor(() =>
      expect(fetchApiEnvelopeMock).toHaveBeenCalledWith("/api/account/orders/7001/cancel", { method: "POST" })
    );
  });

  it("doesn't offer payment once the hold has ended", async () => {
    await renderOrdersWithDetail(unpaidDetail(null), unpaidOrder);
    expect(await screen.findByText(/The hold has ended/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Pay now" })).not.toBeInTheDocument();
  });

  function twoItemDetail(overrides: Record<string, unknown> = {}) {
    const base = makeOrderDetailPayload();
    const [line] = base.order.orderDetails;
    const variantStock = [
      { variantId: "11", sizeId: "1", sizeName: "M", quantity: 1 },
      { variantId: "12", sizeId: "2", sizeName: "L", quantity: 1 },
    ];
    return {
      ...base,
      order: {
        ...base.order,
        orderDetails: [
          { ...line, productDetails: [{ ...line.productDetails[0], variantStock, categoryDetails: [{ exchangeEligible: true }] }] },
          { ...line, orderDetailId: "502", variantId: "21", productDetails: [{ ...line.productDetails[0], name: "Second Saree" }] },
        ],
      },
      ...overrides,
    };
  }

  it("shows one card per order, with its status and tracking once", async () => {
    await renderOrdersWithDetail(twoItemDetail());
    expect(await screen.findByText("Second Saree")).toBeInTheDocument();
    expect(screen.getAllByRole("article")).toHaveLength(1);
    expect(screen.getAllByText("Order #7001")).toHaveLength(1);
    expect(screen.getAllByText("Track order")).toHaveLength(1);
    expect(screen.getByText("Size M · Qty 1")).toBeInTheDocument();
    expect(screen.getByText("Test Saree")).toBeInTheDocument();
  });

  it("requests an exchange for an eligible item", async () => {
    const user = userEvent.setup();
    await renderOrdersWithDetail(twoItemDetail());
    await user.click(await screen.findByRole("button", { name: "Request exchange" }));
    await user.selectOptions(screen.getByLabelText("New size"), "L");
    await user.type(screen.getByLabelText("Reason for exchange"), "Too small");
    await user.click(screen.getByRole("button", { name: "Submit exchange" }));
    await waitFor(() =>
      expect(fetchApiEnvelopeMock).toHaveBeenCalledWith(
        "/api/account/orders/7001/exchanges",
        expect.objectContaining({ body: JSON.stringify({ orderDetailId: "501", desiredVariantId: "12", reason: "Too small" }) })
      )
    );
  });

  it("cancels a single item inside the cancellation window", async () => {
    const user = userEvent.setup();
    const processing = { statusName: "processing", shipments: [], fulfillmentState: "not_shipped" };
    await renderOrdersWithDetail(twoItemDetail(processing), { statusName: "processing", orderDate: new Date().toISOString() });
    expect(await screen.findByRole("button", { name: "Cancel full order" })).toBeEnabled();
    // "not_shipped" must not read as shipped.
    expect(screen.getByText("· Placed")).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "Cancel item" })[1]);
    await user.click(screen.getByRole("button", { name: "Yes, cancel item" }));
    await waitFor(() => expect(JSON.stringify(fetchApiEnvelopeMock.mock.calls)).toContain("502"));
  });

  it("only mentions a refund on a cancelled order that was paid for", async () => {
    const cancelled = { statusName: "cancelled" };
    const { unmount } = await renderOrdersWithDetail(twoItemDetail({ ...cancelled, shipments: [], paymentState: "unpaid" }), cancelled);
    expect(await screen.findByText("Second Saree")).toBeInTheDocument();
    expect(screen.queryByText(/refund/i)).toBeNull();
    expect(screen.queryByText("Track order")).toBeNull();
    unmount();
    await renderOrdersWithDetail(twoItemDetail({ ...cancelled, shipments: [], paymentState: "paid" }), cancelled);
    expect(await screen.findByText("Your refund is being processed.")).toBeInTheDocument();
  });

  it("asks for a message before opening a support email", async () => {
    const user = userEvent.setup();
    await renderOrdersWithDetail(makeOrderDetailPayload());
    await user.click(screen.getByRole("button", { name: "Support" }));
    await user.click(screen.getByRole("button", { name: "Write email" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Please describe your issue.");
    expect(screen.getByLabelText("Message")).toHaveAttribute("aria-invalid", "true");
  });

  // Skipped while RETURNS_ENABLED = false in order-card.tsx (2026-09-12,
  // testing the exchange flow in isolation) — all four assert on return UI that's currently
  // gated off. Re-enable alongside that flag.
  it.skip("shows return selection controls only for eligible prepaid delivered orders within window", async () => {
    await renderOrdersWithDetail(makeOrderDetailPayload());
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Test Saree" })).toBeInTheDocument();
      expect(screen.getByText("Request return")).toBeInTheDocument();
    });
  });

  it.skip("does not show return selection for COD orders and shows prepaid-only copy", async () => {
    await renderOrdersWithDetail(
      makeOrderDetailPayload({ paymentMethod: "cod" }),
      { paymentMethod: "cod" }
    );
    await waitFor(() => {
      expect(screen.queryByText("Request return")).not.toBeInTheDocument();
      expect(
        screen.getByText("Returns are available only for prepaid orders.")
      ).toBeInTheDocument();
    });
  });

  it.skip("does not show return selection after return window closes", async () => {
    await renderOrdersWithDetail(
      makeOrderDetailPayload({
        deliveredAt: new Date(Date.now() - 30 * 24 * 60 * 60 * 1000).toISOString(),
        returnWindowDays: 7,
      }),
      { returnWindowDays: 7 }
    );
    await waitFor(() => {
      expect(screen.queryByText("Request return")).not.toBeInTheDocument();
      expect(screen.getByText("Return window closed.")).toBeInTheDocument();
    });
  });

  it.skip("renders return/refund status labels from return request state", async () => {
    await renderOrdersWithDetail(
      makeOrderDetailPayload({
        returnRequests: [
          {
            returnId: "88",
            orderId: "7001",
            userId: "1",
            status: "refund_pending",
            reason: "Color mismatch",
            createdAt: "2026-04-24T10:00:00Z",
            items: [
              {
                returnId: "88",
                orderDetailId: "501",
                quantity: "1",
                refundAmountMinor: "150000",
                status: "refund_pending",
              },
            ],
          },
        ],
      })
    );
    await waitFor(() => {
      expect(screen.getByText("Refund processing")).toBeInTheDocument();
    });
  });
});
