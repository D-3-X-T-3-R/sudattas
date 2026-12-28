import { gqlAdmin } from "@/lib/graphqlAdmin";
import { validateProductImages } from "@/lib/image-file-validation";

export async function uploadProductImage(file: File, productId: string, displayOrder: number) {
  const error = validateProductImages([file]);
  if (error) throw new Error(error);
  const contentType = file.type || "application/octet-stream";
  const data = await gqlAdmin<{
    getPresignedUploadUrl?: Array<{ uploadUrl: string; key: string }>;
  }>(
    `query GetPresignedUploadUrl($input: GetPresignedUploadUrl!) {
      getPresignedUploadUrl(input: $input) { uploadUrl key }
    }`,
    { input: { productId, filename: file.name, contentType, displayOrder } }
  );
  const upload = data.getPresignedUploadUrl?.[0];
  if (!upload?.uploadUrl || !upload.key) {
    throw new Error("The server did not provide an image upload URL.");
  }

  let response: Response;
  try {
    response = await fetch(upload.uploadUrl, {
      method: "PUT",
      headers: { "Content-Type": contentType },
      body: file,
    });
  } catch {
    throw new Error("The browser could not reach Cloudflare R2. Check the connection and whether the bucket allows uploads from this admin site.");
  }
  if (!response.ok) {
    throw new Error(`Cloudflare R2 rejected the upload (HTTP ${response.status}).`);
  }
  return upload.key;
}

export async function uploadNewProductImages(files: File[], uploaded: WeakMap<File, string>) {
  if (files.length === 0) throw new Error("At least one product photo is required.");
  const error = validateProductImages(files);
  if (error) throw new Error(error);
  const keys: string[] = [];
  for (const [index, file] of files.entries()) {
    try {
      // Product ID 0 requests a staged upload before a product exists.
      const key = uploaded.get(file) ?? await uploadProductImage(file, "0", index);
      uploaded.set(file, key);
      keys.push(key);
    } catch (error) {
      const reason = error instanceof Error ? error.message : "Upload failed.";
      throw new Error(`Photo "${file.name}" could not upload. ${reason}`);
    }
  }
  return keys;
}
