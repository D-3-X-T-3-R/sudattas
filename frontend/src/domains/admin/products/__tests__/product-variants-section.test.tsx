import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { ProductVariantsSection } from "../components/product-variants-section";
import type { AdminProductVariantRow } from "@/lib/schemas";

function Editor({ onAddColor = vi.fn() }) {
  const [variants, setVariants] = useState<AdminProductVariantRow[]>([{
    sizeId: "", colorId: "", additionalPricePaise: "", quantityAvailable: "", reorderLevel: "",
  }]);
  return <ProductVariantsSection variants={variants} setVariants={setVariants} categoryId="5"
    sizes={[{ sizeId: "free", sizeName: "Free Size" }, { sizeId: "32", sizeName: "32", categoryId: "5" }]}
    colors={[]} onAddColor={onAddColor} />;
}

describe("product variant controls", () => {
  it("offers and selects category sizes from the database", async () => {
    render(<Editor />);
    expect(screen.queryByRole("option", { name: "Free Size" })).not.toBeInTheDocument();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Variant 1 size" }), "32");
    expect(screen.getByRole("combobox", { name: "Variant 1 size" })).toHaveValue("32");
  });

  it("creates and selects a color from the dropdown", async () => {
    const user = userEvent.setup();
    const onAddColor = vi.fn().mockResolvedValue({ colorId: "red", colorName: "Red" });
    render(<Editor onAddColor={onAddColor} />);
    await user.selectOptions(screen.getByRole("combobox", { name: "Variant 1 color" }), "__add__");
    await user.type(screen.getByLabelText("Color name"), "Red");
    await user.click(screen.getByRole("button", { name: "Add color" }));
    expect(onAddColor).toHaveBeenCalledWith("Red");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
