import { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProductImagesDialogs, type AdminReorderableImage } from "../components/product-images-dialogs";

it("confirms a new product's photo order after a touch drag", async () => {
  const first = new File(["first"], "first.jpg", { type: "image/jpeg" });
  const second = new File(["second"], "second.jpg", { type: "image/jpeg" });
  const confirmFiles = vi.fn();
  function Harness() {
    const [reviewImagesList, setReviewImagesList] = useState<AdminReorderableImage[]>([
      { type: "new", file: first, previewUrl: "blob:first" },
      { type: "new", file: second, previewUrl: "blob:second" },
    ]);
    return <ProductImagesDialogs
      imageDialogOpen setImageDialogOpen={() => {}} onCancelReview={() => {}}
      reorderImagesOpen={false} setReorderImagesOpen={() => {}}
      existingProductImages={[]} imagePreviews={["blob:first", "blob:second"]} imageFiles={[first, second]}
      reviewImagesList={reviewImagesList} setReviewImagesList={setReviewImagesList}
      setImageFiles={confirmFiles} setOrderedProductImages={() => {}} setExistingProductImages={() => {}}
      reorderableImages={[]} setReorderableImages={() => {}}
      productImagesLoadKey="" getImageUrlWithCacheBuster={() => ""}
    />;
  }
  const user = userEvent.setup();
  render(<Harness />);
  const photo = screen.getByRole("button", { name: "Drag photo 2 to reorder" });
  const target = screen.getByRole("button", { name: "Drag photo 1 to reorder" });
  const grid = photo.closest("[data-no-back-swipe]")!;
  const hitTest = document.elementFromPoint;
  document.elementFromPoint = vi.fn(() => target);
  try {
    const pointer = { pointerType: "touch", pointerId: 1, isPrimary: true, button: 0 };
    fireEvent.pointerDown(photo, { ...pointer, clientX: 200, clientY: 100 });
    fireEvent.pointerMove(grid, { ...pointer, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(grid, { ...pointer, clientX: 100, clientY: 100 });
  } finally {
    document.elementFromPoint = hitTest;
  }
  expect(confirmFiles).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Confirm" }));
  expect(confirmFiles).toHaveBeenCalledWith([second, first]);
});
