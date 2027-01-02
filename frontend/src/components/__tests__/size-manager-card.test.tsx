import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { SizeManagerCard } from "@/components/admin/size-manager-card";
import { createSize, updateSize } from "@/lib/admin-queries";

vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
vi.mock("@/lib/admin-queries", () => ({
  fetchSizes: vi.fn().mockResolvedValue([
    { sizeId: "shared", sizeName: "Free Size", categoryId: null },
    { sizeId: "32", sizeName: "32", categoryId: "5" },
  ]),
  fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "5", name: "Blouses" }]),
  createSize: vi.fn().mockResolvedValue({ sizeId: "34", sizeName: "34", categoryId: "5" }),
  updateSize: vi.fn().mockResolvedValue({ sizeId: "32", sizeName: "32", categoryId: null }),
  deleteSize: vi.fn(),
}));

function renderManager() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  render(<QueryClientProvider client={client}><SizeManagerCard /></QueryClientProvider>);
}

it("creates sizes with the selected category ID", async () => {
  const user = userEvent.setup();
  renderManager();
  await screen.findByText("Free Size");
  await user.selectOptions(screen.getByLabelText("Category", { exact: true }), "5");
  expect(screen.getByText("32", { exact: true })).toBeVisible();
  expect(screen.queryByText("Free Size")).not.toBeInTheDocument();
  await user.type(screen.getByPlaceholderText("e.g. 32 or XL"), "34");
  await user.click(screen.getByRole("button", { name: "Add", exact: true }));
  await waitFor(() => expect(createSize).toHaveBeenCalledWith("34", "5"));
});

it("can return a category size to the shared set", async () => {
  const user = userEvent.setup();
  renderManager();
  await screen.findByText("Free Size");
  await user.selectOptions(screen.getByLabelText("Category", { exact: true }), "5");
  await user.selectOptions(screen.getByLabelText("Category for size 32"), "");
  await waitFor(() => expect(updateSize).toHaveBeenCalledWith("32", "32", null));
});
