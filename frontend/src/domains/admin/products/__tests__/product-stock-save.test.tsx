import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import AdminProductsPage from "@/app/imtheboss/products/page";
import { gqlAdmin } from "@/lib/graphqlAdmin";
import { fetchProductById, fetchProductsList } from "@/lib/admin-queries";

const toast = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: toast }) }));
vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn() }));
vi.mock("@/lib/admin-queries", async (original) => ({
  ...await original<typeof import("@/lib/admin-queries")>(),
  fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "1", name: "Sarees" }]),
  fetchProductsList: vi.fn(), fetchProductById: vi.fn(),
  fetchSizes: vi.fn().mockResolvedValue([{ sizeId: "free", sizeName: "Free Size" }]),
  fetchColors: vi.fn().mockResolvedValue([]), fetchFabrics: vi.fn().mockResolvedValue([]),
  fetchWeaves: vi.fn().mockResolvedValue([]), fetchOccasions: vi.fn().mockResolvedValue([]),
  searchProductMoods: vi.fn().mockResolvedValue([]),
}));

type InventoryInput = { inventoryId: string; quantityAvailable?: string; reorderLevel?: string; expectedQuantityAvailable?: string };

/** The stock row on the server, saved by the same rules as the backend's update_inventory_item. */
const server = { stock: 5, reorder: 1, updates: [] as InventoryInput[] };
function saveStock(input: InventoryInput) {
  server.updates.push(input);
  const { quantityAvailable: next, expectedQuantityAvailable: seen } = input;
  if (next !== undefined && next !== seen) {
    if (seen !== undefined && Number(seen) !== server.stock) {
      throw new Error(`Stock changed from ${seen} to ${server.stock} while you were editing. Reload and enter the stock again`);
    }
    server.stock = Number(next);
  }
  if (input.reorderLevel !== undefined) server.reorder = Number(input.reorderLevel);
}

const product = {
  productId: "7", name: "Red saree", description: "Silk", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000",
  categoryId: "1", sku: "SDB_C001_0055_RS_OLD123", careInstructions: "Hand Wash", productStatusId: "2", images: [{ imageId: "1", url: "photo.jpg" }],
  variantStock: [{ variantId: "3", sizeId: "free", sizeName: "Free Size", colorId: null, additionalPricePaise: "0", quantity: 5 }],
};

beforeEach(() => {
  sessionStorage.clear();
  toast.mockReset();
  Object.assign(server, { stock: 5, reorder: 1, updates: [] });
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  vi.mocked(gqlAdmin).mockReset().mockImplementation(async (query, variables) => {
    const input = (variables as { input?: InventoryInput } | undefined)?.input;
    if (query.includes("mutation UpdateProduct(")) return { updateProduct: [{ productId: "7", name: "Red saree" }] };
    if (query.includes("query SearchInventoryByVariant")) {
      return { searchInventoryItem: [{ inventoryId: "30", variantId: "3", quantityAvailable: String(server.stock), reorderLevel: String(server.reorder) }] };
    }
    if (query.includes("mutation UpdateInventoryItem")) saveStock(input!);
    return {};
  });
});

async function openEditor() {
  const user = userEvent.setup();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  render(<QueryClientProvider client={client}><AdminProductsPage /></QueryClientProvider>);
  await user.click(await screen.findByRole("button", { name: "Edit Red saree" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("Red saree"));
  const type = async (tab: RegExp, label: string, value: string) => {
    await user.click(screen.getByRole("tab", { name: tab }));
    await user.clear(screen.getByLabelText(label));
    await user.type(screen.getByLabelText(label), value);
  };
  const save = async () => {
    vi.mocked(fetchProductsList).mockClear();
    await user.click(screen.getByRole("button", { name: "Update", exact: true }));
    // The product list is loaded again as the last step of a save.
    await waitFor(() => expect(fetchProductsList).toHaveBeenCalled());
  };
  return { type, save };
}

const savedProduct = () => vi.mocked(gqlAdmin).mock.calls.find(([query]) => query.includes("mutation UpdateProduct("))?.[1];

it("keeps a sale made while the name and price were being edited", async () => {
  const { type, save } = await openEditor();
  server.stock = 4; // A customer buys one.
  await type(/Basic/, "Name *", "Crimson saree");
  await save();
  expect(savedProduct()).toMatchObject({ product: { name: "Crimson saree" } });
  expect(server.stock).toBe(4);
  expect(server.updates.every((update) => update.quantityAvailable === undefined)).toBe(true);
});

it("saves a changed stock number together with the number the form showed", async () => {
  const { type, save } = await openEditor();
  await type(/Size & stock/, "Variant 1 quantity", "9");
  await save();
  expect(server.stock).toBe(9);
  expect(server.updates).toEqual([{ inventoryId: "30", quantityAvailable: "9", expectedQuantityAvailable: "5" }]);
});

it("tells the admin why a changed stock number was refused after a sale", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const { type, save } = await openEditor();
  server.stock = 4;
  await type(/Size & stock/, "Variant 1 quantity", "9");
  await save();
  expect(server.stock).toBe(4);
  expect(toast).toHaveBeenCalledWith(expect.objectContaining({
    variant: "error", description: expect.stringContaining("Stock changed from 5 to 4 while you were editing"),
  }));
});

it("saves a new reorder level without touching the stock", async () => {
  const { type, save } = await openEditor();
  server.stock = 4;
  await type(/Size & stock/, "Variant 1 reorder level", "2");
  await save();
  expect(server).toMatchObject({ stock: 4, reorder: 2 });
});

describe("the maximum per order", () => {
  it("shows the saved limit and saves a new one as a number", async () => {
    vi.mocked(fetchProductById).mockResolvedValue({ ...product, maxPerOrder: 2 });
    const { type, save } = await openEditor();
    await userEvent.click(screen.getByRole("tab", { name: /Details/ }));
    expect(screen.getByLabelText("Maximum per order")).toHaveValue("2");
    await type(/Details/, "Maximum per order", "1");
    await save();
    expect(savedProduct()).toMatchObject({ product: { maxPerOrder: 1 } });
  });

  it("removes the limit when the box is emptied", async () => {
    vi.mocked(fetchProductById).mockResolvedValue({ ...product, maxPerOrder: 2 });
    const { save } = await openEditor();
    await userEvent.click(screen.getByRole("tab", { name: /Details/ }));
    await userEvent.clear(screen.getByLabelText("Maximum per order"));
    await save();
    expect(savedProduct()).toMatchObject({ product: { maxPerOrder: 0 } });
  });

  it.each(["0", "1000", "1.5", "two"])("refuses %s and says what to enter", async (wrong) => {
    const { type } = await openEditor();
    await type(/Details/, "Maximum per order", wrong);
    await userEvent.click(screen.getByRole("button", { name: "Update", exact: true }));
    expect(await screen.findByText("Enter a whole number from 1 to 999, or leave it empty for no limit")).toBeVisible();
    expect(savedProduct()).toBeUndefined();
  });
});
