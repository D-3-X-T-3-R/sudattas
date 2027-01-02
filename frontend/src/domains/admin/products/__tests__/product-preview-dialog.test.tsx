import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ProductPreviewDialog } from "../components/product-preview-dialog";
import { fetchAdminProductPreview } from "@/lib/admin-product-preview";
import type { ProductListRowWithVariantStock } from "@/lib/graphql-types";

vi.mock("@/lib/admin-product-preview", () => ({ fetchAdminProductPreview: vi.fn() }));

const initialProduct = { productId: "10", name: "Blouse", amountPaise: "5000", formatted: "₹50.00", stockQuantity: "999" };
const freshProduct: ProductListRowWithVariantStock = {
  ...initialProduct, amountPaise: "100000", formatted: "₹1,000.00",
  variantStock: [
    { variantId: "v1", sizeId: "32", sizeName: "32", colorId: "red", colorName: "Red", quantity: 3, reorderLevel: 4, additionalPricePaise: "25000" },
    { variantId: "v2", sizeId: "34", sizeName: "34", colorId: "blue", colorName: "Blue", quantity: 0, reorderLevel: 0, additionalPricePaise: "0" },
    { variantId: "v3", sizeId: "0", sizeName: "Free Size", colorId: "black", colorName: "Black", quantity: 4, reorderLevel: 1, additionalPricePaise: "12550" },
    { variantId: "v4", sizeId: "0", sizeName: "Free Size", colorId: "white", colorName: "White", quantity: 2, reorderLevel: 0, additionalPricePaise: null },
  ],
};

function renderPreview() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } });
  const onClose = vi.fn();
  render(<QueryClientProvider client={client}><ProductPreviewDialog product={initialProduct} open onClose={onClose}
    categoryNameById={{}} getProductStatusLabel={() => "Active"} /></QueryClientProvider>);
  return { onClose };
}

beforeEach(() => {
  vi.mocked(fetchAdminProductPreview).mockReset();
  const matchMedia = window.matchMedia.bind(window);
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({ ...matchMedia(query), matches: true }));
});
afterEach(() => { vi.restoreAllMocks(); });

it("swipes the admin product photo and ignores a vertical scroll", async () => {
  vi.mocked(fetchAdminProductPreview).mockResolvedValue({ ...freshProduct, images: [{ imageId: "1", url: "/first.jpg" }, { imageId: "2", url: "/second.jpg" }] });
  renderPreview();
  const gallery = screen.getByRole("group", { name: "Product photos" });
  await waitFor(() => expect(within(gallery).getByRole("img")).toHaveAttribute("src", "/first.jpg?v=1"));
  const start = { clientX: 200, clientY: 100 };
  fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
  fireEvent.touchMove(gallery, { touches: [{ clientX: 50, clientY: 105 }], changedTouches: [{ clientX: 50, clientY: 105 }] });
  expect(gallery.querySelector<HTMLElement>("[data-gallery-track]")?.style.transform).toContain("150px");
  fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 50, clientY: 105 }] });
  await waitFor(() => expect(within(gallery).getByRole("img")).toHaveAttribute("src", "/second.jpg?v=2"));
  fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
  fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 150, clientY: 270 }] });
  expect(within(gallery).getByRole("img")).toHaveAttribute("src", "/second.jpg?v=2");
});

it("shows current stock and complete variant prices, including every free-size color", async () => {
  vi.mocked(fetchAdminProductPreview).mockResolvedValue(freshProduct);
  const user = userEvent.setup();
  const { onClose } = renderPreview();
  const first = await screen.findByRole("article", { name: "Variant v1" });
  expect(fetchAdminProductPreview).toHaveBeenCalledWith("10");
  expect(within(first).getByRole("heading", { name: "32 · Red" })).toBeVisible();
  expect(within(first).getByText("3")).toBeVisible();
  expect(within(first).getByText("₹250.00")).toBeVisible();
  expect(within(first).getByText("₹1,250.00")).toBeVisible();
  expect(within(first).getByText(/Low stock/)).toBeVisible();
  expect(within(screen.getByRole("article", { name: "Variant v2" })).getByText(/Out of stock/)).toBeVisible();
  expect(screen.getByRole("article", { name: "Variant v3" })).toHaveTextContent("Free Size · Black");
  expect(screen.getByRole("article", { name: "Variant v4" })).toHaveTextContent("Free Size · White");
  expect(screen.getByLabelText("Total stock")).toHaveTextContent(/^9$/);
  expect(screen.queryByText("999", { exact: true })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Close" }));
  expect(onClose).toHaveBeenCalledOnce();
});

it("loads variant details in their own section and supports retry after a failure", async () => {
  vi.mocked(fetchAdminProductPreview).mockRejectedValueOnce(new Error("Offline")).mockResolvedValueOnce(freshProduct);
  const user = userEvent.setup();
  renderPreview();
  expect(screen.getByRole("status", { name: "Loading variant details" })).toBeVisible();
  expect(screen.getByRole("heading", { name: "Blouse" })).toBeVisible();
  expect(await screen.findByText("Could not load current variant details.")).toBeVisible();
  expect(screen.queryByText("No variants have been added for this product.")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("article", { name: "Variant v1" })).toBeVisible();
});

it("shows an empty state and zero stock when a product has no variants", async () => {
  vi.mocked(fetchAdminProductPreview).mockResolvedValue({ ...freshProduct, variantStock: [] });
  renderPreview();
  expect(await screen.findByText("No variants have been added for this product.")).toBeVisible();
  await waitFor(() => expect(screen.getByLabelText("Total stock")).toHaveTextContent(/^0$/));
});
