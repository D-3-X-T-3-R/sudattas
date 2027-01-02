import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import React from "react";
import { ProductDetailView } from "@/components/product-detail-view";
import type { Product } from "@/lib/schemas";

vi.mock("next/navigation", () => ({
  useRouter: () => ({ push: vi.fn() }),
}));

vi.mock("next-auth/react", () => ({
  useSession: () => ({ status: "unauthenticated", data: null }),
}));

vi.mock("@/context/storefront-login-context", () => ({
  useStorefrontLogin: () => ({ openLogin: vi.fn() }),
}));

vi.mock("next/image", () => ({
  default: (props: Record<string, unknown>) => {
    const { src = "", alt = "", ...rest } = props;
    delete rest.fill;
    delete rest.unoptimized;
    delete rest.priority;
    return React.createElement("img", { src: String(src), alt: String(alt), ...rest });
  },
}));

const product: Product = {
  id: "p-1",
  name: "Test Saree",
  collection: "Saree",
  price: 1299,
  pricePaise: 129900,
  rating: 4.2,
  reviews: 12,
  fabric: "Cotton",
  occasion: "Festive",
  description: "A test product",
  image: "/test.jpg",
  imageAlt: "Test Saree",
  variantStock: [
    { sizeId: "s", sizeName: "S", quantity: 2 },
    { sizeId: "m", sizeName: "M", quantity: 0 },
  ],
};

const { flyToIcon } = vi.hoisted(() => ({ flyToIcon: vi.fn() }));
vi.mock("@/lib/fly-to-icon", () => ({ flyToIcon }));

describe("ProductDetailView", () => {
  it("flies the photo to the bag only after the item was added", async () => {
    const onAddToCart = vi.fn().mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    flyToIcon.mockClear();
    render(<ProductDetailView product={product} wished={false} onToggleWish={vi.fn()} onAddToCart={onAddToCart} />);
    const add = screen.getByRole("button", { name: "ADD TO BAG" });
    await userEvent.click(add);
    expect(flyToIcon).not.toHaveBeenCalled();
    await userEvent.click(add);
    expect(flyToIcon).toHaveBeenCalledWith("bag", document.getElementById("pdp-main-image"), add);
  });
  it.each([[false, 1], [true, 0]])("flies to the wishlist only when adding (already wished: %s)", async (wished, flights) => {
    flyToIcon.mockClear();
    render(<ProductDetailView product={product} wished={wished} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    await userEvent.click(screen.getByRole("button", { name: /wishlist/i }));
    expect(flyToIcon).toHaveBeenCalledTimes(flights);
  });
  it.each([true, false, undefined])("shows category-based exchange eligibility (%s) beside the box contents", (exchangeEligible) => {
    render(<ProductDetailView product={{ ...product, exchangeEligible }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const section = screen.getByRole("region", { name: "Exchanges" });
    expect(section.previousElementSibling).toHaveAttribute("aria-label", "In the box");
    expect(within(section).getByText(exchangeEligible === true ? "Eligible for size exchange" : exchangeEligible === false ? "Not eligible for exchange or return" : "Contact us to confirm exchange eligibility")).toBeVisible();
    expect(within(section).getByRole("link")).toHaveAttribute("href", exchangeEligible === undefined ? "/contact" : "/returns-exchanges");
  });
  it("stops the quantity at the shop's limit for one order, and says so", async () => {
    const stock = [{ sizeId: "s", sizeName: "S", quantity: 9 }];
    const { rerender } = render(<ProductDetailView product={{ ...product, variantStock: stock, maxPerOrder: 2 }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByText("Limit 2 per order")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Increase quantity" }));
    expect(screen.getByRole("button", { name: "Increase quantity" })).toBeDisabled();
    rerender(<ProductDetailView product={{ ...product, variantStock: stock, maxPerOrder: null }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.queryByText(/per order/)).toBeNull();
    expect(screen.getByRole("button", { name: "Increase quantity" })).toBeEnabled();
  });
  it("renders the description once and supplies dimensions for every gallery image", () => {
    const { container } = render(<ProductDetailView product={product}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getAllByText(product.description)).toHaveLength(1);
    for (const image of container.querySelectorAll("img")) {
      expect(Number(image.getAttribute("width"))).toBeGreaterThan(0);
      expect(Number(image.getAttribute("height"))).toBeGreaterThan(0);
    }
  });
  it("opens the selected photo in the viewer and restores focus on close", async () => {
    const user = userEvent.setup();
    render(<ProductDetailView product={{ ...product, images: ["/first.jpg", "/second.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    await user.click(screen.getByRole("button", { name: "Show photo 2" }));
    const opener = screen.getByRole("button", { name: "Enlarge photo 2 of Test Saree" });
    await user.click(opener);
    expect(within(screen.getByRole("dialog")).getByRole("img")).toHaveAttribute("src", "/second.jpg");
    await user.click(screen.getByRole("button", { name: "Close photo viewer" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });
  it("does not open the viewer when a photo drag generates a click", () => {
    render(<ProductDetailView product={{ ...product, images: ["/first.jpg", "/second.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const gallery = screen.getByRole("group", { name: "Product photos" });
    fireEvent.touchStart(gallery, { touches: [{ clientX: 200, clientY: 100 }], changedTouches: [{ clientX: 200, clientY: 100 }] });
    fireEvent.touchMove(gallery, { touches: [{ clientX: 175, clientY: 100 }], changedTouches: [{ clientX: 175, clientY: 100 }] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 175, clientY: 100 }] });
    fireEvent.click(screen.getByRole("button", { name: "Enlarge photo 1 of Test Saree" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("moves during a short drag and animates back without changing the photo", async () => {
    render(<ProductDetailView product={{ ...product, images: ["/first.jpg", "/second.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const gallery = screen.getByRole("group", { name: "Product photos" });
    const slide = gallery.querySelector<HTMLElement>('[data-slot-offset="0"]')!;
    const position = () => Number(slide.style.getPropertyValue("--position"));
    const start = { clientX: 200, clientY: 100 };
    const end = { clientX: 175, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [end], changedTouches: [end] });
    expect(position()).toBeCloseTo(-25 / window.innerWidth);
    expect(gallery).toHaveAttribute("data-dragging");
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [end] });
    expect(position()).toBe(0);
    expect(gallery).toHaveAttribute("data-settling");
    await waitFor(() => expect(gallery).not.toHaveAttribute("data-settling"));
    expect(within(gallery).getByRole("img")).toHaveAttribute("src", "/first.jpg");
  });
  it("swipes photos in either direction while ignoring vertical scrolling and pinch gestures", async () => {
    render(<ProductDetailView product={{ ...product, images: ["/first.jpg", "/second.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const gallery = screen.getByRole("group", { name: "Product photos" });
    const photo = () => within(gallery).getByRole("img");
    const nextPhoto = gallery.querySelector('[data-slot-offset="1"] img');
    const start = { clientX: 200, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [{ clientX: 50, clientY: 105 }], changedTouches: [{ clientX: 50, clientY: 105 }] });
    expect(Number(gallery.querySelector<HTMLElement>('[data-slot-offset="0"]')?.style.getPropertyValue("--position"))).toBeCloseTo(-150 / window.innerWidth);
    expect(photo()).toHaveAttribute("src", "/first.jpg");
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 50, clientY: 105 }] });
    await waitFor(() => expect(photo()).toHaveAttribute("src", "/second.jpg"));
    // The same element moved to the centre; it was not reloaded.
    expect(photo()).toBe(nextPhoto);
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 150, clientY: 270 }] });
    expect(photo()).toHaveAttribute("src", "/second.jpg");
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [start, { clientX: 100, clientY: 100 }] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 50, clientY: 100 }] });
    expect(photo()).toHaveAttribute("src", "/second.jpg");
    const rightStart = { clientX: 50, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [rightStart], changedTouches: [rightStart] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [start] });
    await waitFor(() => expect(photo()).toHaveAttribute("src", "/first.jpg"));
  });
  it("shows neighbouring photos in a loop and moves to one when it is tapped", async () => {
    const { container } = render(<ProductDetailView product={{ ...product, images: ["/1.jpg", "/2.jpg", "/3.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const slide = (offset: number) => container.querySelector<HTMLElement>(`[data-slot-offset="${offset}"]`)!;
    expect(slide(-1).querySelector("img")).toHaveAttribute("src", "/3.jpg");
    expect(slide(1).querySelector("img")).toHaveAttribute("src", "/2.jpg");
    fireEvent.click(slide(-1));
    await waitFor(() => expect(screen.getByRole("button", { name: "Enlarge photo 3 of Test Saree" })).toBeVisible());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("shows a single photo without neighbours", () => {
    const { container } = render(<ProductDetailView product={{ ...product, images: ["/only.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(container.querySelectorAll("[data-slot-offset]")).toHaveLength(1);
    expect(screen.queryByRole("button", { name: "Show photo 1" })).not.toBeInTheDocument();
  });
  it.each([true, false, null])("uses the blouse-piece flag (%s) for the package contents", (included) => {
    render(<ProductDetailView product={{ ...product, hasBlousePiece: included }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "In the box" })).toBeVisible();
    expect(screen.getByText("Saree only")).toBeVisible();
    if (included) expect(screen.getByText("A blouse piece comes with the saree")).toBeVisible();
    else expect(screen.queryByText("Comes with")).not.toBeInTheDocument();
  });
  it("leaves out details the product does not have", () => {
    render(<ProductDetailView product={{ ...product, fabric: "", occasion: "Festive" }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByText("Festive")).toBeInTheDocument();
    expect(screen.queryByText("Material")).not.toBeInTheDocument();
    expect(screen.queryByText("N/A")).not.toBeInTheDocument();
  });

  it("uses the actual category for non-saree package contents", () => {
    render(<ProductDetailView product={{ ...product, collection: "Jewellery", hasBlousePiece: false }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByText("Jewellery", { selector: "p" })).toBeVisible();
    expect(screen.queryByText("Saree only")).not.toBeInTheDocument();
  });
  it("shows the selected blouse size price and only product-specific sizes", async () => {
    const user = userEvent.setup();
    render(<ProductDetailView product={{ ...product, variantStock: [
      { variantId: "v32", sizeId: "32", sizeName: "32", quantity: 2, additionalPricePaise: "0" },
      { variantId: "v34", sizeId: "34", sizeName: "34", quantity: 2, additionalPricePaise: "10000" },
    ] }} sizes={[{ sizeId: "s", sizeName: "S" }]} wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.queryByRole("button", { name: "S", exact: true })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "34", exact: true }));
    expect(screen.getByText(/1,399/)).toBeInTheDocument();
  });
  it("lets user adjust quantity and add selected size to bag", async () => {
    const user = userEvent.setup();
    const onAddToCart = vi.fn();

    render(
      <ProductDetailView
        product={product}
        sizes={[
          { sizeId: "s", sizeName: "S" },
          { sizeId: "m", sizeName: "M" },
        ]}
        wished={false}
        onToggleWish={vi.fn()}
        onAddToCart={onAddToCart}
      />
    );

    expect(screen.getByRole("button", { name: "M" })).toBeDisabled();
    expect(screen.getByRole("link", { name: /size & fit guide/i })).toHaveAttribute("href", "/size-fit-guide");

    await user.click(screen.getByRole("button", { name: "Increase quantity" }));
    await user.click(screen.getByRole("button", { name: "ADD TO BAG" }));

    expect(onAddToCart).toHaveBeenCalledWith(product, 2, "S");
  });

  it("shows no size selector or fit guidance copy for free-size products", () => {
    render(
      <ProductDetailView
        product={{
          ...product,
          variantStock: [{ sizeId: "free", sizeName: "Free Size", quantity: 4 }],
        }}
        wished={false}
        onToggleWish={vi.fn()}
        onAddToCart={vi.fn()}
      />
    );

    expect(screen.queryByText(/does not use standard size variants/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/select size/i)).not.toBeInTheDocument();
    expect(screen.queryByText("Care Instructions")).not.toBeInTheDocument();
  });

  it("shows the care instructions provided by the product", async () => {
    const user = userEvent.setup();
    render(<ProductDetailView product={{ ...product, careInstructions: "Wipe clean with a dry cloth." }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    await user.click(screen.getByText("Care Instructions"));
    expect(screen.getByText("Wipe clean with a dry cloth.")).toBeVisible();
  });
});
