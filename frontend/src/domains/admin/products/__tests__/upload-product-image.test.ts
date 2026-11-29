import { gqlAdmin } from "@/lib/graphqlAdmin";
import { uploadProductImage } from "../upload-product-image";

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
