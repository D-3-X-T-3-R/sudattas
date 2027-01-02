import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { Dispatch, SetStateAction } from "react";
import AdminProductsPage from "@/app/imtheboss/products/page";
import { gqlAdmin } from "@/lib/graphqlAdmin";
import { fetchProductsList, fetchProductById, fetchOccasions } from "@/lib/admin-queries";
import { generateProductCode } from "@/lib/product-sku";

const toast = vi.hoisted(() => vi.fn());
vi.mock("@/lib/product-sku", async (original) => ({
  ...await original<typeof import("@/lib/product-sku")>(),
  generateProductCode: vi.fn(async (name: string) => `${(name.match(/[A-Za-z]+/g) ?? []).map(word => word[0]).join("").toUpperCase()}_A1B2C3`),
}));
vi.mock("@/components/ui/toast", () => ({ useToast: () => ({ showToast: toast }) }));
vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn() }));
vi.mock("@/lib/admin-queries", async (original) => ({
  ...await original<typeof import("@/lib/admin-queries")>(),
  fetchCategories: vi.fn().mockResolvedValue([{ categoryId: "1", name: "Sarees" }, { categoryId: "2", name: "Mens kurta" }]),
  fetchProductsList: vi.fn().mockResolvedValue([]),
  fetchProductById: vi.fn(),
  searchProductMoodMappings: vi.fn().mockResolvedValue([]),
  fetchSizes: vi.fn().mockResolvedValue([{ sizeId: "free", sizeName: "Free Size" }]),
  fetchColors: vi.fn().mockResolvedValue([]), fetchFabrics: vi.fn().mockResolvedValue([]),
  fetchWeaves: vi.fn().mockResolvedValue([]), fetchOccasions: vi.fn().mockResolvedValue([]),
  searchProductMoods: vi.fn().mockResolvedValue([]),
}));
vi.mock("@/domains/admin/products/components/product-images-section", () => ({
  ProductImagesSection: ({ setImageFiles, setImageError }: { setImageFiles: Dispatch<SetStateAction<File[]>>; setImageError: (message: string) => void }) =>
    <button type="button" data-product-photo-picker onClick={() => { setImageError(""); setImageFiles([new File(["image"], "image.jpg", { type: "image/jpeg" })]); }}>Choose photos</button>,
}));
vi.mock("@/domains/admin/products/upload-product-image", () => ({ uploadNewProductImages: vi.fn().mockResolvedValue(["uploaded.jpg"]), uploadProductImage: vi.fn() }));

beforeEach(() => {
  sessionStorage.clear();
  vi.mocked(gqlAdmin).mockReset();
  vi.mocked(fetchProductsList).mockResolvedValue([]);
  vi.mocked(fetchProductById).mockReset();
  vi.mocked(fetchOccasions).mockResolvedValue([]);
  vi.mocked(generateProductCode).mockClear();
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

it.each([undefined, "", "   "])("autofills a missing edit slug (%s), follows name edits, and respects a manual override", async (slug) => {
  const user = userEvent.setup();
  const product = { productId: "6", name: "kurti_5", slug, formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "KURTI_5" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit kurti_5" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("kurti_5"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("Slug")).toHaveValue("kurti-5");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  const name = screen.getByLabelText("Name *");
  await user.clear(name);
  await user.type(name, "Cotton Kurti");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  const slugInput = screen.getByLabelText("Slug");
  expect(slugInput).toHaveValue("cotton-kurti");
  await user.clear(slugInput);
  await user.type(slugInput, "custom-kurti");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(name, " Blue");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(slugInput).toHaveValue("custom-kurti");
});

it("regenerates a saved slug when opening edit, then follows name changes", async () => {
  const user = userEvent.setup();
  const product = { productId: "6", name: "kurti_5", slug: "existing-kurti", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "KURTI_5" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit kurti_5" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("kurti_5"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("Slug")).toHaveValue("kurti-5");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.clear(screen.getByLabelText("Name *"));
  await user.type(screen.getByLabelText("Name *"), "Renamed Kurti");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("Slug")).toHaveValue("renamed-kurti");
});

it("corrects Emerald Blossom's stale slug immediately on edit without changing its name", async () => {
  const user = userEvent.setup();
  const product = { productId: "366", name: "Emerald Blossom", slug: "4-emerald-blossom", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "EMERALD" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit Emerald Blossom" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("Emerald Blossom"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("Slug")).toHaveValue("emerald-blossom");
  expect(gqlAdmin).not.toHaveBeenCalledWith(expect.stringContaining("mutation UpdateProduct"), expect.anything());
});

it.each([undefined, "", "   "])("autofills missing edit SEO fields (%s) from the product name and description", async (metadata) => {
  const user = userEvent.setup();
  const product = { productId: "6", name: "kurti_5", description: "Soft cotton with a relaxed silhouette.", metaTitle: metadata, metaDescription: metadata, formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "KURTI_5" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit kurti_5" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("kurti_5"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO title")).toHaveValue("kurti_5 | Sudatta's Designer Boutique");
  expect(screen.getByLabelText("SEO description")).toHaveValue(product.description);
});

it("replaces stale saved SEO fields on opening edit while preserving manual overrides in the session", async () => {
  const user = userEvent.setup();
  const product = { productId: "6", name: "kurti_5", description: "", metaTitle: "Saved title", metaDescription: "Saved description", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "KURTI_5" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit kurti_5" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("kurti_5"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO title")).toHaveValue("kurti_5 | Sudatta's Designer Boutique");
  expect(screen.getByLabelText("SEO description")).toHaveValue("Buy kurti_5 online from Sudatta's.");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.clear(screen.getByLabelText("Name *"));
  await user.type(screen.getByLabelText("Name *"), "Cotton Kurti");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO title")).toHaveValue("Cotton Kurti | Sudatta's Designer Boutique");
  expect(screen.getByLabelText("SEO description")).toHaveValue("Buy Cotton Kurti online from Sudatta's.");
  await user.clear(screen.getByLabelText("SEO title"));
  await user.type(screen.getByLabelText("SEO title"), "My custom title");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(screen.getByLabelText("Name *"), " Blue");
  await user.type(screen.getByLabelText("Description"), "Updated cotton details.");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO title")).toHaveValue("My custom title");
  expect(screen.getByLabelText("SEO description")).toHaveValue("Updated cotton details.");
  await user.clear(screen.getByLabelText("SEO description"));
  await user.type(screen.getByLabelText("SEO description"), "My custom description");
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(screen.getByLabelText("Description"), " More details.");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO description")).toHaveValue("My custom description");
});

it("corrects Emerald Blossom's stale SEO metadata from its current name and description on edit", async () => {
  const user = userEvent.setup();
  const product = { productId: "366", name: "Emerald Blossom", description: "Cotton kurti with floral details.", metaTitle: "4.Emerald Blossom | Old title", metaDescription: "Outdated product description.", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "EMERALD" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit Emerald Blossom" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("Emerald Blossom"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText("SEO title")).toHaveValue("Emerald Blossom | Sudatta's Designer Boutique");
  expect(screen.getByLabelText("SEO description")).toHaveValue(product.description);
  expect(gqlAdmin).not.toHaveBeenCalledWith(expect.stringContaining("mutation UpdateProduct"), expect.anything());
});

it("generates a disabled product code from the name and description when adding", async () => {
  const user = userEvent.setup();
  renderPage();
  await user.click(productAction());
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(screen.getByLabelText("Name *"), "Ivory Silk Kurti");
  await user.type(screen.getByLabelText("Description"), "Soft cotton.");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText(/Product code/)).toBeDisabled();
  await waitFor(() => expect(screen.getByLabelText(/Product code/)).toHaveValue("ISK_A1B2C3"));
  expect(generateProductCode).toHaveBeenLastCalledWith("Ivory Silk Kurti", "Soft cotton.");
  expect(screen.getByLabelText("Generated SKU")).toBeDisabled();
});

it("shows the stored product code disabled in edit mode and preserves the SKU", async () => {
  const user = userEvent.setup();
  const product = { productId: "6", name: "kurti_5", formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "SDB_C001_0055_K_AB12CD" };
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit kurti_5" }));
  await waitFor(() => expect(screen.getByLabelText("Name *")).toHaveValue("kurti_5"));
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText(/Product code/)).toHaveValue("K_AB12CD");
  expect(screen.getByLabelText(/Product code/)).toBeDisabled();
  expect(screen.getByLabelText("SKU")).toHaveValue(product.sku);
  expect(screen.getByLabelText("SKU")).toBeDisabled();
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(screen.getByLabelText("Name *"), " Blue");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByLabelText(/Product code/)).toHaveValue("K_AB12CD");
  expect(screen.getByLabelText("SKU")).toHaveValue(product.sku);
});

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
  expect(within(tabs).getAllByRole("tab").map((tab) => tab.getAttribute("aria-label"))).toEqual(["Photos", "Basic", "Size & stock", "Details", "Moods"]);
  expect(within(tabs).getByRole("tab", { name: "Photos" })).toHaveAttribute("aria-selected", "true");
  expect(screen.queryByText("Manage categories")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Next" }));
  expect(within(tabs).getByRole("tab", { name: "Photos needs attention" })).toHaveAttribute("aria-selected", "true");
  await user.click(screen.getByRole("button", { name: "Choose photos" }));
  expect(within(tabs).getByRole("tab", { name: /Photos complete/ })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Next" }));
  expect(within(tabs).getByRole("tab", { name: "Basic" })).toHaveAttribute("aria-selected", "true");
  expect(within(tabs).getByRole("tab", { name: "Basic" })).not.toHaveClass("text-[var(--color-error)]");
  await user.click(screen.getByRole("button", { name: "Next" }));
  const name = screen.getByLabelText("Name *");
  await waitFor(() => expect(name).toHaveFocus());
  await user.type(name, "Test product");
  await user.type(screen.getByLabelText("Price (₹) *"), "1000");
  await user.type(screen.getByLabelText(/Cost price/), "100000");
  await user.keyboard("{Enter}");
  expect(screen.getByText(/cost price up to ₹99,990/)).toBeInTheDocument();
  await user.clear(screen.getByLabelText(/Cost price/));
  await user.type(screen.getByLabelText(/Cost price/), "550");
  await user.keyboard("{Enter}");
  expect(within(tabs).getByRole("tab", { name: "Size & stock" })).toHaveAttribute("aria-selected", "true");
  await user.click(screen.getByRole("button", { name: "Next" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "+ Add variant" })).toHaveFocus());
  await user.click(screen.getByRole("button", { name: "Back" }));
  expect(within(tabs).getByRole("tab", { name: /Basic/ })).toHaveAttribute("aria-selected", "true");
  expect(name).toHaveValue("Test product");
});

it("offers Add product only on the last step and ignores a double tap on Next", async () => {
  const user = userEvent.setup();
  renderPage();
  await user.click(productAction());
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.type(screen.getByLabelText("Name *"), "Test product");
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  await waitFor(() => expect(screen.getByLabelText(/Product code/)).toHaveValue("TP_A1B2C3"));
  expect(screen.queryByRole("button", { name: "Add product" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Next" }));
  expect(screen.getByText("Care instructions are required")).toBeInTheDocument();
  await user.selectOptions(screen.getByLabelText(/Care instructions/), "Hand Wash");
  const preview = screen.getByText("Live preview").closest("[data-product-preview]");
  expect(preview).toHaveClass("max-lg:hidden");
  await user.dblClick(screen.getByRole("button", { name: "Next" }));
  expect(screen.getByRole("tab", { name: "Moods" })).toHaveAttribute("aria-selected", "true");
  expect(preview).not.toHaveClass("max-lg:hidden");
  await new Promise((resolve) => setTimeout(resolve, 550));
  await user.click(productAction());
  expect(screen.getByRole("tab", { name: "Photos needs attention" })).toHaveAttribute("aria-selected", "true");
});

it("shows blouse-piece only for sarees and submits the generated code and the order limit during creation", async () => {
  const user = userEvent.setup();
  renderPage();
  await user.click(productAction());
  await user.click(screen.getByRole("button", { name: "Choose photos" }));
  await user.click(screen.getByRole("tab", { name: "Basic", exact: true }));
  await user.type(screen.getByLabelText("Name *"), "Test product");
  await user.type(screen.getByLabelText("Price (₹) *"), "1000");
  await user.type(screen.getByLabelText(/Cost price/), "550");
  const category = screen.getByLabelText("Category *");
  await user.selectOptions(category, "2");
  await user.click(screen.getByRole("tab", { name: "Details", exact: true }));
  expect(screen.queryByRole("switch", { name: "Comes with a blouse piece" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("tab", { name: /Basic/ }));
  await user.selectOptions(category, "1");
  await user.click(screen.getByRole("tab", { name: "Details", exact: true }));
  expect(screen.getByRole("switch", { name: "Comes with a blouse piece" })).toBeVisible();
  const sku = screen.getByLabelText(/Product code/);
  expect(sku).toBeDisabled();
  await waitFor(() => expect(sku).toHaveValue("TP_A1B2C3"));
  expect(screen.getByLabelText("Generated SKU")).toHaveValue("SDB_C001_0055_TP_A1B2C3");
  await user.selectOptions(screen.getByLabelText(/Care instructions/), "Hand Wash");
  await user.type(screen.getByLabelText("Maximum per order"), "2");
  await user.click(screen.getByRole("tab", { name: "Size & stock", exact: true }));
  await user.click(screen.getByRole("button", { name: "+ Add variant" }));
  await user.selectOptions(screen.getByLabelText("Variant 1 size"), "free");
  await user.type(screen.getByLabelText("Variant 1 quantity"), "3");
  await user.click(screen.getByRole("tab", { name: "Moods" }));
  await user.click(productAction());
  await waitFor(() => expect(gqlAdmin).toHaveBeenCalledWith(expect.stringContaining("mutation CreateProduct"), expect.objectContaining({ product: expect.objectContaining({ productCode: "TP_A1B2C3", maxPerOrder: 2 }) })));
});

it.each(["none", "code", "sku"])("updates cost and only replaces saved identifiers after explicit regeneration (%s)", async (regenerate) => {
  const user = userEvent.setup();
  const product = { productId: "1", name: "Existing saree", occasion: "Wedding", occasions: ["Wedding"], formatted: "1,000.00", amountPaise: "100000", costPricePaise: "55000", categoryId: "1", sku: "SDB_C001_0055_ES_OLD123", careInstructions: "Hand Wash", productStatusId: "2", images: [{ imageId: "1", url: "photo.jpg" }], variantStock: [{ variantId: "1", sizeId: "free", sizeName: "Free Size", colorId: null, additionalPricePaise: "0", quantity: 3 }] };
  vi.mocked(fetchOccasions).mockResolvedValue([{ occasionId: "1", occasionName: "Wedding" }, { occasionId: "2", occasionName: "Casual" }]);
  vi.mocked(fetchProductsList).mockResolvedValue([product]);
  vi.mocked(fetchProductById).mockResolvedValue(product);
  vi.mocked(gqlAdmin).mockImplementation(async (query) => {
    if (query.includes("mutation UpdateProduct")) throw new Error("cost_price_paise: test stop after submission");
    return {};
  });
  renderPage();
  await user.click(await screen.findByRole("button", { name: "Edit Existing saree" }));
  await user.click(await screen.findByRole("tab", { name: /Basic/ }));
  const cost = screen.getByLabelText(/Cost price/);
  expect(cost).toHaveValue("550.00");
  expect(screen.getByLabelText("SKU")).toHaveValue(product.sku);
  expect(screen.getByLabelText("SKU")).toHaveAttribute("readonly");
  await user.clear(cost);
  await user.type(cost, "1250.50");
  expect(screen.getByLabelText("SKU")).toHaveValue(product.sku);
  await user.click(screen.getByRole("tab", { name: /Details/ }));
  expect(screen.getByRole("checkbox", { name: "Wedding" })).toBeChecked();
  await user.click(screen.getByRole("checkbox", { name: "Casual" }));
  if (regenerate !== "none") {
    const code = regenerate === "code" ? "ES_A1B2C3" : "ES_OLD123";
    vi.mocked(generateProductCode).mockClear();
    await user.click(screen.getByRole("button", { name: regenerate === "code" ? "Regenerate product code" : "Regenerate SKU", exact: true }));
    await waitFor(() => expect(screen.getByLabelText(/^Product code/)).toHaveValue(code));
    expect(screen.getByLabelText(/^Product code/)).toBeDisabled();
    expect(screen.getByLabelText("SKU")).toBeDisabled();
    expect(screen.getByLabelText("SKU")).toHaveValue(`SDB_C001_0126_${code}`);
    if (regenerate === "sku") expect(generateProductCode).not.toHaveBeenCalled();
    expect(gqlAdmin).not.toHaveBeenCalledWith(expect.stringContaining("mutation UpdateProduct"), expect.anything());
  }
  // Existing variant loading uses a separate endpoint; create a valid row if none was returned.
  await user.click(screen.getByRole("tab", { name: /Size & stock/ }));
  if (!screen.queryByLabelText("Variant 1 size")) {
    await user.click(screen.getByRole("button", { name: "+ Add variant" }));
    await user.selectOptions(screen.getByLabelText("Variant 1 size"), "free");
    await user.type(screen.getByLabelText("Variant 1 quantity"), "3");
  }
  await user.click(screen.getByRole("button", { name: "Update", exact: true }));
  await waitFor(() => expect(gqlAdmin).toHaveBeenCalledWith(expect.stringContaining("mutation UpdateProduct"), expect.objectContaining({ product: expect.objectContaining({ costPricePaise: "125050", occasion: '["Wedding","Casual"]' }) })));
  const update = vi.mocked(gqlAdmin).mock.calls.find(([query]) => query.includes("mutation UpdateProduct"));
  const payload = update?.[1] as { product: { productCode?: string } };
  if (regenerate !== "none") expect(payload.product.productCode).toBe(regenerate === "code" ? "ES_A1B2C3" : "ES_OLD123");
  else expect(payload.product).not.toHaveProperty("productCode");
});
