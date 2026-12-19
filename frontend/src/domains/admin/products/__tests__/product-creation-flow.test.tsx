import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Dispatch, SetStateAction } from "react";
import AdminProductsPage from "@/app/imtheboss/products/page";
import { gqlAdmin } from "@/lib/graphqlAdmin";
import { fetchProductsList } from "@/lib/admin-queries";

const toast = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: toast }) }));
vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn() }));
vi.mock("@/lib/admin-queries", async (original) => ({
  ...await original<typeof import("@/lib/admin-queries")>(),
  fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "1", name: "Sarees" }, { categoryId: "2", name: "Mens kurta" }]),
  fetchProductsList: vi.fn().mockResolvedValue([]),
  fetchSizes: vi.fn().mockResolvedValue([{ sizeId: "free", sizeName: "Free Size" }]),
  fetchColors: vi.fn().mockResolvedValue([]), fetchFabrics: vi.fn().mockResolvedValue([]),
  fetchWeaves: vi.fn().mockResolvedValue([]), fetchOccasions: vi.fn().mockResolvedValue([]),
  searchProductMoods: vi.fn().mockResolvedValue([]),
}));
vi.mock("@/domains/admin/products/components/product-images-section", () => ({
  ProductImagesSection: ({ setImageFiles }: { setImageFiles: Dispatch<SetStateAction<File[]>> }) =>
    <button type="button" data-product-photo-picker onClick={() => setImageFiles([new File(["image"], "image.jpg", { type: "image/jpeg" })])}>Choose photos</button>,
}));
vi.mock("@/domains/admin/products/upload-product-image", () => ({ uploadNewProductImages: vi.fn().mockResolvedValue(["uploaded.jpg"]), uploadProductImage: vi.fn() }));

beforeEach(() => {
  sessionStorage.clear();
  vi.mocked(gqlAdmin).mockReset();
  URL.createObjectURL = vi.fn(() => "blob:test-photo");
  URL.revokeObjectURL = vi.fn();
});

function renderPage() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  render(<QueryClientProvider client={client}><AdminProductsPage /></QueryClientProvider>);
}

function productAction() {
  const buttons = screen.getAllByRole("button", { name: "Add product", exact: true });
  return buttons.find((button) => button.getAttribute("type") === "submit") ?? buttons[0];
}

it("sends the product search term as a name-or-SKU query", async () => {
  const user = userEvent.setup();
  renderPage();
  await user.type(screen.getByLabelText("Name or SKU"), "KURTA-123");
  await waitFor(() => expect(fetchProductsList).toHaveBeenLastCalledWith(expect.objectContaining({ nameOrSku: "KURTA-123" })));
});

it("starts with photos, indicates completion and focuses invalid inputs in step order", async () => {
  const user = userEvent.setup();
  renderPage();
  await user.click(productAction());
  const tabs = screen.getByRole("tablist", { name: "Product form sections" });
  expect(within(tabs).getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Photos", "Basic", "Size & stock", "Details", "Moods"]);
  expect(within(tabs).getByRole("tab", { name: "Photos" })).toHaveAttribute("aria-selected", "true");
  expect(screen.queryByText("Manage categories")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Choose photos" }));
  expect(within(tabs).getByRole("tab", { name: /Photos complete/ })).toBeInTheDocument();
  await user.click(productAction());
  const name = screen.getByLabelText("Name *");
  await waitFor(() => expect(name).toHaveFocus());
  await user.type(name, "Test product");
  await user.type(screen.getByLabelText("Price (₹) *"), "1000");
  await user.click(productAction());
  await waitFor(() => expect(screen.getByRole("button", { name: "+ Add variant" })).toHaveFocus());
});

it("shows blouse-piece only for sarees and sends a duplicate SKU back to its field", async () => {
  const user = userEvent.setup();
  vi.mocked(gqlAdmin).mockRejectedValue(new Error("SKU already exists. Enter a unique SKU."));
  renderPage();
  await user.click(productAction());
  await user.click(screen.getByRole("button", { name: "Choose photos" }));
  await user.click(screen.getByRole("tab", { name: "Basic", exact: true }));
  await user.type(screen.getByLabelText("Name *"), "Test product");
  await user.type(screen.getByLabelText("Price (₹) *"), "1000");
  const category = screen.getByLabelText("Category *");
  await user.selectOptions(category, "2");
  await user.click(screen.getByRole("tab", { name: "Details", exact: true }));
  expect(screen.queryByRole("checkbox", { name: "Has blouse piece" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.selectOptions(category, "1");
  await user.click(screen.getByRole("tab", { name: "Details", exact: true }));
  expect(screen.getByRole("checkbox", { name: "Has blouse piece" })).toBeVisible();
  const sku = screen.getByLabelText(/SKU/);
  await user.type(sku, "DUPLICATE-SKU");
  await user.selectOptions(screen.getByLabelText(/Care instructions/), "Hand Wash");
  await user.click(screen.getByRole("tab", { name: "Size & stock", exact: true }));
  await user.click(screen.getByRole("button", { name: "+ Add variant" }));
  await user.selectOptions(screen.getByLabelText("Variant 1 size"), "free");
  await user.type(screen.getByLabelText("Variant 1 quantity"), "3");
  await user.click(productAction());
  await waitFor(() => expect(sku).toHaveFocus());
  expect(sku).toHaveAttribute("aria-invalid", "true");
});
