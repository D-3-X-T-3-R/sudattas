import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { searchPaymentIntentsAdmin } from "@/lib/admin-payment-intents";
import AdminPaymentsPage from "./page";

vi.mock("@/lib/admin-payment-intents", () => ({ searchPaymentIntentsAdmin: vi.fn() }));

it("queries the entered payment ID without a search submit", async () => {
  vi.mocked(searchPaymentIntentsAdmin).mockResolvedValue([]);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<QueryClientProvider client={client}><AdminPaymentsPage /></QueryClientProvider>);
  const user = userEvent.setup();
  await user.type(screen.getByRole("textbox", { name: "Razorpay payment ID" }), "pay_123");
  await waitFor(() => expect(searchPaymentIntentsAdmin).toHaveBeenLastCalledWith({
    orderId: undefined, razorpayPaymentId: "pay_123", status: undefined,
  }));
  expect(screen.queryByRole("button", { name: "Search", exact: true })).not.toBeInTheDocument();
});
