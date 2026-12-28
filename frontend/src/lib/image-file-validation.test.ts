import { validateProductImages } from "./image-file-validation";

it("rejects non-images, oversized images and excessive file counts before uploading", () => {
  expect(validateProductImages([new File(["text"], "notes.txt", { type: "text/plain" })])).toMatch(/image files only/);
  const large = new File([new Uint8Array(10 * 1024 * 1024 + 1)], "large.jpg", { type: "image/jpeg" });
  expect(validateProductImages([large])).toMatch(/10 MB/);
  const image = new File(["image"], "photo.jpg", { type: "image/jpeg" });
  expect(validateProductImages(Array(21).fill(image))).toMatch(/20/);
  expect(validateProductImages([image])).toBeNull();
});
