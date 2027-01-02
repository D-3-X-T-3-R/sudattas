import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import AdminCustomersPage from "./page";

vi.mock("@/lib/admin-queries", () => ({
  fetchAllCustomersList: async () => [
    { userId: "9123", fullName: "Asha", email: "asha@example.test", phone: "+91 80010 55440", authProvider: "phone" },
    { userId: "42", fullName: "Mira", email: "mira@example.test", phone: "+91 (9123) 49000", authProvider: "phone" },
  ],
  fetchAllOrdersList: async () => [],
}));

vi.mock("@/domains/admin/customers/components/customer-profile-dialog", () => ({
  CustomerProfileDialog: () => null,
}));

it("filters by partial phone digits as you type, independently of customer ID", async () => {
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<QueryClientProvider client={queryClient}><AdminCustomersPage /></QueryClientProvider>);
  await screen.findByText("Asha");
  await screen.findByText("Mira");
  const user = userEvent.setup();
  const phone = screen.getByRole("textbox", { name: "Phone number" });

  await user.type(phone, "91");
  expect(screen.getByText("Asha")).toBeVisible();
  expect(screen.getByText("Mira")).toBeVisible();
  await user.type(phone, "23-4");
  expect(screen.queryByText("Asha")).not.toBeInTheDocument();
  expect(screen.getByText("Mira")).toBeVisible();
  await user.clear(phone);
  expect(screen.getByText("Asha")).toBeVisible();
});
