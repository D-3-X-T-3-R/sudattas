import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StorefrontCollectionPageContent } from "@/components/storefront-collection-page-content";
import type { StorefrontCollectionPageData } from "@/lib/storefront-collection-page";

vi.mock("@/components/footer", () => ({ Footer: () => null }));

const data: StorefrontCollectionPageData = {
  categoryId: "sarees", categoryName: "Sarees", categorySlug: "sarees",
  products: ["S", "M"].map((size, index) => ({
    id: String(index), slug: `saree-${size.toLowerCase()}`, name: `${size} Saree`,
    priceLabel: "₹1,000", pricePaise: 100000, imageUrl: "/test.webp",
    categoryId: "sarees", categoryName: "Sarees", fabric: "Cotton", weave: "Handwoven",
    occasion: "Festive", hasBlousePiece: true, stockQuantity: "5",
    variantStock: [{ variantId: String(index), sizeId: size, sizeName: size, quantity: 5 }],
  })),
};

it("uses draft filters with Apply, Reset and dismissal semantics on category pages", async () => {
  const user = userEvent.setup();
  render(<StorefrontCollectionPageContent data={data} />);
  const trigger = screen.getByRole("button", { name: "Filters" });
  await user.click(trigger);
  let dialog = screen.getByRole("dialog", { name: "Filters" });
  expect(within(dialog).getByRole("button", { name: "RESET" })).toBeDisabled();
  await user.click(within(dialog).getByRole("checkbox", { name: "S1" }));
  expect(screen.getByText("M Saree")).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Close" }));
  await user.click(trigger);
  dialog = screen.getByRole("dialog", { name: "Filters" });
  expect(within(dialog).getByRole("checkbox", { name: "S1" })).not.toBeChecked();
  await user.click(within(dialog).getByRole("checkbox", { name: "S1" }));
  await user.click(within(dialog).getByRole("button", { name: "APPLY" }));
  expect(screen.queryByRole("heading", { name: "M Saree" })).not.toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "S Saree" })).toBeInTheDocument();
  expect(trigger).toHaveFocus();
  await user.click(trigger);
  dialog = screen.getByRole("dialog", { name: "Filters" });
  await user.click(within(dialog).getByRole("button", { name: "RESET" }));
  expect(screen.queryByText("M Saree")).not.toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "APPLY" }));
  expect(screen.getByRole("heading", { name: "M Saree" })).toBeInTheDocument();
});
