import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import AdminProductsPage from "@/app/imtheboss/products/page";
import { validateAdminFormVariables } from "@/lib/admin-form-validation";
import { gqlAdmin } from "@/lib/graphqlAdmin";
import { fetchProductById, fetchProductsList } from "@/lib/admin-queries";

vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: vi.fn() }) }));
vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn() }));
vi.mock("@/lib/admin-queries", async (original) => ({
  ...await original<typeof import("@/lib/admin-queries")>(),
  fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "1", name: "Sarees" }]),
  fetchProductsList: vi.fn(), fetchProductById: vi.fn(),
  fetchSizes: vi.fn().mockResolvedValue([{ sizeId: "8", sizeName: "Free Size" }]),
  fetchColors: vi.fn().mockResolvedValue([{ colorId: "5", colorName: "Red" }]), fetchFabrics: vi.fn().mockResolvedValue([]),
  fetchWeaves: vi.fn().mockResolvedValue([]), fetchOccasions: vi.fn().mockResolvedValue([]),
  searchProductMoods: vi.fn().mockResolvedValue([]),
}));

const product = {
  productId: "7", name: "Red saree", description: "Silk", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000",
  categoryId: "1", sku: "SDB_C001_0055_RS_OLD123", careInstructions: "Hand Wash", productStatusId: "2", images: [{ imageId: "1", url: "photo.jpg" }],
  variantStock: [{ variantId: "3", sizeId: "8", sizeName: "Free Size", colorId: "5", colorName: "Red", additionalPricePaise: "0", quantity: 5 }],
};

beforeEach(() => {
  sessionStorage.clear();
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  vi.mocked(gqlAdmin).mockReset().mockImplementation(async (query) => {
    if (query.includes("mutation UpdateProduct(")) return { updateProduct: [{ productId: "7", name: "Red saree" }] };
    if (query.includes("query SearchInventoryByVariant")) {
      return { searchInventoryItem: [{ inventoryId: "30", variantId: "3", quantityAvailable: "5", reorderLevel: "1" }] };
    }
    return {};
  });
});

async function saveAfter(change: (user: ReturnType<typeof userEvent.setup>) => Promise<void>) {
  const user = userEvent.setup();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  render(<QueryClientProvider client={client}><AdminProductsPage /></QueryClientProvider>);
  await user.click(await screen.findByRole("button", { name: "Edit Red saree" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("Red saree"));
  await user.click(screen.getByRole("tab", { name: /Size & stock/ }));
  await change(user);
  vi.mocked(fetchProductsList).mockClear();
  await user.click(screen.getByRole("button", { name: "Update", exact: true }));
  await waitFor(() => expect(fetchProductsList).toHaveBeenCalled());
  const call = vi.mocked(gqlAdmin).mock.calls.find(([query]) => query.includes("mutation UpdateProductVariant("));
  const variables = call?.[1] as { input: Record<string, unknown> };
  // The real client checks every form like this before sending it.
  expect(() => validateAdminFormVariables(call![0], variables)).not.toThrow();
  return variables.input;
}

it("removes the colour when the admin chooses none", async () => {
  const input = await saveAfter(async (user) => {
    await user.selectOptions(screen.getByLabelText("Variant 1 color"), "");
  });
  expect(input).toMatchObject({ variantId: "3", sizeId: "8", clearColor: true });
  expect(input).not.toHaveProperty("colorId");
});

it("keeps the colour when it was not touched", async () => {
  const input = await saveAfter(async () => {});
  expect(input).toMatchObject({ colorId: "5" });
  expect(input).not.toHaveProperty("clearColor");
});
