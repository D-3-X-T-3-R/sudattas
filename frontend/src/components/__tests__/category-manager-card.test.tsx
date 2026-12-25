import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { CategoryManagerCard } from "@/components/admin/category-manager-card";
import { deleteCategory } from "@/lib/admin-category-queries";

vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
vi.mock("@/lib/admin-queries", () => ({ fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "7", name: "Shrugs" }]) }));
vi.mock("@/lib/admin-category-queries", () => ({ createCategory: vi.fn(), updateCategory: vi.fn(), deleteCategory: vi.fn() }));

it("opens category deletion in Settings and keeps failures visible for correction", async () => {
  const user = userEvent.setup();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  vi.mocked(deleteCategory).mockRejectedValueOnce(new Error("Move assigned products to another category first.")).mockResolvedValueOnce();
  render(<QueryClientProvider client={client}><CategoryManagerCard /></QueryClientProvider>);
  await user.click(await screen.findByRole("button", { name: "Delete Shrugs" }));
  const dialog = screen.getByRole("dialog");
  await user.click(within(dialog).getByRole("button", { name: "Delete", exact: true }));
  expect(await within(dialog).findByRole("alert")).toHaveTextContent("Move assigned products");
  await user.click(within(dialog).getByRole("button", { name: "Delete", exact: true }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(deleteCategory).toHaveBeenCalledWith("7");
});
