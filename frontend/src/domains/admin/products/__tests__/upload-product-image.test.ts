import { gqlAdmin } from "@/lib/graphqlAdmin";
import { uploadNewProductImages, uploadProductImage } from "../upload-product-image";

vi.mock("@/lib/graphqlAdmin", () => ({ gqlAdmin: vi.fn() }));

const file = new File(["image"], "jewellery.jpg", { type: "image/jpeg" });
const uploadUrl = "https://example.test/presigned";

beforeEach(() => {
  vi.mocked(gqlAdmin).mockResolvedValue({
    getPresignedUploadUrl: [{ uploadUrl, key: "product/jewellery.jpg" }],
  });
});

afterEach(() => vi.unstubAllGlobals());

it("rejects an HTTP error instead of returning a key for a missing image", async () => {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(null, { status: 403 })));

  await expect(uploadProductImage(file, "303", 0)).rejects.toThrow("HTTP 403");
});

it("returns the attachment key after a successful upload", async () => {
  const put = vi.fn().mockResolvedValue(new Response(null, { status: 200 }));
  vi.stubGlobal("fetch", put);

  await expect(uploadProductImage(file, "303", 0)).resolves.toBe("product/jewellery.jpg");
  expect(put).toHaveBeenCalledWith(uploadUrl, {
    method: "PUT",
    headers: { "Content-Type": "image/jpeg" },
    body: file,
  });
});

it("blocks product creation on a failed photo and reuses successful uploads on retry", async () => {
  const second = new File(["second"], "second.jpg", { type: "image/jpeg" });
  const photos = [file, second];
  const uploaded = new WeakMap<File, string>();
  const put = vi.fn()
    .mockResolvedValueOnce(new Response(null, { status: 200 }))
    .mockResolvedValueOnce(new Response(null, { status: 403 }))
    .mockResolvedValueOnce(new Response(null, { status: 200 }));
  vi.stubGlobal("fetch", put);
  vi.mocked(gqlAdmin)
    .mockResolvedValueOnce({ getPresignedUploadUrl: [{ uploadUrl, key: "product/new/first.jpg" }] })
    .mockResolvedValueOnce({ getPresignedUploadUrl: [{ uploadUrl, key: "product/new/failed.jpg" }] })
    .mockResolvedValueOnce({ getPresignedUploadUrl: [{ uploadUrl, key: "product/new/second.jpg" }] });
  const createProduct = vi.fn();
  const save = async () => createProduct(await uploadNewProductImages(photos, uploaded));

  await expect(save()).rejects.toThrow('Photo "second.jpg" could not upload');
  expect(createProduct).not.toHaveBeenCalled();

  await save();
  expect(createProduct).toHaveBeenCalledOnce();
  expect(createProduct).toHaveBeenCalledWith(["product/new/first.jpg", "product/new/second.jpg"]);
  expect(put).toHaveBeenCalledTimes(3);
  expect(put.mock.calls.map(([, options]) => options.body)).toEqual([file, second, second]);
});

it("tells the server the size of the file, which the upload link is then limited to", async () => {
  vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(null, { status: 200 })));

  await uploadProductImage(file, "303", 0);

  const [, variables] = vi.mocked(gqlAdmin).mock.lastCall!;
  expect(variables).toMatchObject({ input: { contentType: "image/jpeg", contentLength: file.size } });
});

it.each(["image/svg+xml", "image/gif", "image/heic", ""])("refuses a %s file before asking for a link", async (type) => {
  vi.mocked(gqlAdmin).mockClear();

  await expect(uploadProductImage(new File(["x"], "photo", { type }), "303", 0))
    .rejects.toThrow("JPEG, PNG, WebP or AVIF");
  expect(gqlAdmin).not.toHaveBeenCalled();
});
