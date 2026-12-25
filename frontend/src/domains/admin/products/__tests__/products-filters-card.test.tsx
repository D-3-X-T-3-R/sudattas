import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { ProductsFiltersCard, type ProductsFiltersState } from "../components/products-filters-card";

const empty: ProductsFiltersState = {
  searchName: "", searchCategoryId: "", searchProductStatusId: "", searchMoodId: "",
  searchPriceMinRupees: "", searchPriceMaxRupees: "", searchLimit: "20", searchFabric: "", searchWeave: "", searchOccasion: "",
};

it("keeps name search visible and applies or discards popup filter changes", async () => {
  const user = userEvent.setup();
  const changed = vi.fn();
  function Editor() {
    const [filters, setFilters] = useState(empty);
    return <ProductsFiltersCard filters={filters} categories={[{ id: "blouse", name: "Blouses" }]}
      moods={[]} fabrics={[]} weaves={[]} occasions={[]}
      onFiltersChange={(next) => { changed(next); setFilters(next); }} onClear={vi.fn()} onRefresh={vi.fn()} />;
  }
  render(<Editor />);
  expect(screen.getByLabelText("Name or SKU")).toBeVisible();
  expect(screen.queryByLabelText("Category")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Filters" }));
  let popup = screen.getByRole("dialog", { name: "Filters" });
  await user.selectOptions(within(popup).getByLabelText("Category"), "blouse");
  expect(changed).not.toHaveBeenCalled();
  await user.click(within(popup).getByRole("button", { name: "Close" }));
  await user.click(screen.getByRole("button", { name: "Filters" }));
  popup = screen.getByRole("dialog", { name: "Filters" });
  expect(within(popup).getByLabelText("Category")).toHaveValue("");
  await user.selectOptions(within(popup).getByLabelText("Category"), "blouse");
  await user.click(within(popup).getByRole("button", { name: "Apply" }));
  expect(changed).toHaveBeenLastCalledWith({ ...empty, searchCategoryId: "blouse" });
  await user.click(screen.getByRole("button", { name: "Filters" }));
  popup = screen.getByRole("dialog", { name: "Filters" });
  await user.click(within(popup).getByRole("button", { name: "Reset" }));
  expect(changed).toHaveBeenCalledTimes(1);
  await user.click(within(popup).getByRole("button", { name: "Apply" }));
  expect(changed).toHaveBeenLastCalledWith(empty);
});
