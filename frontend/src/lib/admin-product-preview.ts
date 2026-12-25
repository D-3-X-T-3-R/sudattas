import { gqlAdmin } from "@/lib/graphql-client";
import type { ProductListRowWithVariantStock } from "@/lib/graphql-types";

export async function fetchAdminProductPreview(productId: string): Promise<ProductListRowWithVariantStock> {
  const data = await gqlAdmin<{ searchProduct?: ProductListRowWithVariantStock[] }>(
    `query AdminProductPreview($search: SearchProduct!) {
      searchProduct(search: $search) {
        productId name description amountPaise formatted stockQuantity categoryId
        sku slug fabric weave occasion occasions hasBlousePiece careInstructions productStatusId
        images { imageId thumbnailUrl url }
        variantStock(includeAll: true) {
          variantId sizeId sizeName colorId colorName additionalPricePaise quantity reorderLevel
        }
      }
    }`,
    { search: { productId, limit: "1" } }
  );
  const product = data?.searchProduct?.[0];
  if (!product) throw new Error("This product could not be found.");
  return product;
}
