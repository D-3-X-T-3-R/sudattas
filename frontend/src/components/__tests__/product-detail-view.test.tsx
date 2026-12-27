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

describe("ProductDetailView", () => {
  it.each([true, false, undefined])("shows category-based exchange eligibility (%s) beside the box contents", (exchangeEligible) => {
    render(<ProductDetailView product={{ ...product, exchangeEligible }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const section = screen.getByRole("region", { name: "Exchanges" });
    expect(section.previousElementSibling).toHaveAttribute("aria-label", "In the box");
    expect(within(section).getByText(exchangeEligible === true ? "Eligible for size exchange" : exchangeEligible === false ? "Not eligible for exchange or return" : "Contact us to confirm exchange eligibility")).toBeVisible();
    expect(within(section).getByRole("link")).toHaveAttribute("href", exchangeEligible === undefined ? "/contact" : "/returns-exchanges");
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
    const track = gallery.querySelector<HTMLElement>("[data-gallery-track]")!;
    const start = { clientX: 200, clientY: 100 };
    const end = { clientX: 175, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [end], changedTouches: [end] });
    expect(track.style.transform).toContain("25px");
    expect(track.style.transition).toBe("none");
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [end] });
    expect(track.style.transform).toContain("0px");
    expect(track.style.transition).toContain("220ms");
    await waitFor(() => expect(track.style.transition).toBe("none"));
    expect(within(gallery).getByRole("img")).toHaveAttribute("src", "/first.jpg");
  });
  it("swipes photos in either direction while ignoring vertical scrolling and pinch gestures", async () => {
    render(<ProductDetailView product={{ ...product, images: ["/first.jpg", "/second.jpg"] }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    const gallery = screen.getByRole("group", { name: "Product photos" });
    const photo = within(gallery).getByRole("img");
    const start = { clientX: 200, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [{ clientX: 50, clientY: 105 }], changedTouches: [{ clientX: 50, clientY: 105 }] });
    expect(gallery.querySelector<HTMLElement>("[data-gallery-track]")?.style.transform).toContain("150px");
    expect(photo).toHaveAttribute("src", "/first.jpg");
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 50, clientY: 105 }] });
    await waitFor(() => expect(photo).toHaveAttribute("src", "/second.jpg"));
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 150, clientY: 270 }] });
    expect(photo).toHaveAttribute("src", "/second.jpg");
    fireEvent.touchStart(gallery, { touches: [start], changedTouches: [start] });
    fireEvent.touchMove(gallery, { touches: [start, { clientX: 100, clientY: 100 }] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [{ clientX: 50, clientY: 100 }] });
    expect(photo).toHaveAttribute("src", "/second.jpg");
    const rightStart = { clientX: 50, clientY: 100 };
    fireEvent.touchStart(gallery, { touches: [rightStart], changedTouches: [rightStart] });
    fireEvent.touchEnd(gallery, { touches: [], changedTouches: [start] });
    await waitFor(() => expect(photo).toHaveAttribute("src", "/first.jpg"));
  });
  it.each([true, false, null])("uses the blouse-piece flag (%s) for the package contents", (included) => {
    render(<ProductDetailView product={{ ...product, hasBlousePiece: included }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByRole("heading", { name: "In the box" })).toBeVisible();
    if (included) {
      expect(screen.getByText("A blouse piece comes with the saree")).toBeVisible();
      expect(screen.getByText("Saree only")).toBeVisible();
    } else {
      expect(screen.getByText("Saree only")).toBeVisible();
      expect(screen.queryByText("Comes with")).not.toBeInTheDocument();
    }
  });

  it("uses the actual category for non-saree package contents", () => {
    render(<ProductDetailView product={{ ...product, collection: "Jewellery", hasBlousePiece: false }}
      wished={false} onToggleWish={vi.fn()} onAddToCart={vi.fn()} />);
    expect(screen.getByText("Jewellery", { selector: "p" })).toBeVisible();
    expect(screen.queryByText("Saree only")).not.toBeInTheDocument();
    expect(screen.queryByText("Comes with")).not.toBeInTheDocument();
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
