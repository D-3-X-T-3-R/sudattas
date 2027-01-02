use proto::proto::core::{
    ActivateProductRequest, ArchiveProductRequest, CreateProductRequest, DeleteProductRequest,
    GetProductsByIdRequest, GetRelatedProductsRequest, InventoryItemResponse,
    PermanentlyDeleteProductRequest, ProductCreationDetails, ProductCreationVariant,
    ProductVariantResponse, SearchColorRequest, SearchInventoryItemRequest, SearchProductRequest,
    SearchProductVariantRequest, SearchSizeRequest, UpdateProductRequest,
};

use tracing::instrument;

use super::schema::{
    GetRelatedProducts, NewProduct, PermanentlyDeleteProductResult, Product, ProductMutation,
    ProductVariantStock, SearchProduct,
};
use crate::resolvers::{
    convert,
    error::GqlError,
    utils::{connect_grpc_client, parse_i64, to_i64, to_option_i64},
};
use crate::validation::{
    validate_amount_paise, validate_max_length, validate_non_negative_amount_paise,
    validate_sku_slug, MAX_META_DESCRIPTION_LEN, MAX_META_TITLE_LEN,
};

#[instrument(skip_all)]
pub(crate) async fn create_product(product: NewProduct) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let name = product.name;
    let price_paise = parse_i64(&product.price_paise, "price_paise")?;
    validate_amount_paise(price_paise, "price_paise")?;
    let cost_price_paise = parse_i64(&product.cost_price_paise, "cost_price_paise")?;
    validate_non_negative_amount_paise(cost_price_paise, "cost_price_paise")?;
    let description = product.description;
    let category_id = parse_i64(&product.category_id, "category id")?;
    if let Some(ref slug) = product.slug {
        validate_sku_slug(slug, "slug")?;
    }
    if let Some(ref meta_title) = product.meta_title {
        validate_max_length(meta_title, "meta_title", MAX_META_TITLE_LEN)?;
    }
    if let Some(ref meta_description) = product.meta_description {
        validate_max_length(
            meta_description,
            "meta_description",
            MAX_META_DESCRIPTION_LEN,
        )?;
    }
    let product_status_id = product
        .product_status_id
        .as_ref()
        .and_then(|s| s.parse().ok());

    let details = product
        .details
        .map(|details| -> Result<_, GqlError> {
            let variants = details
                .variants
                .into_iter()
                .map(|variant| {
                    let additional_price_paise = variant
                        .additional_price_paise
                        .as_deref()
                        .map(|value| parse_i64(value, "additional price"))
                        .transpose()?;
                    if let Some(price) = additional_price_paise {
                        validate_non_negative_amount_paise(price, "additional_price_paise")?;
                    }
                    Ok(ProductCreationVariant {
                        size_id: parse_i64(&variant.size_id, "size id")?,
                        color_id: variant
                            .color_id
                            .as_deref()
                            .map(|value| parse_i64(value, "color id"))
                            .transpose()?,
                        additional_price_paise,
                        quantity_available: parse_i64(
                            &variant.quantity_available,
                            "quantity available",
                        )?,
                        reorder_level: variant
                            .reorder_level
                            .as_deref()
                            .map(|value| parse_i64(value, "reorder level"))
                            .transpose()?
                            .unwrap_or(0),
                    })
                })
                .collect::<Result<Vec<_>, GqlError>>()?;
            let mood_ids = details
                .mood_ids
                .iter()
                .map(|id| parse_i64(id, "mood id"))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ProductCreationDetails {
                image_keys: details.image_keys,
                variants,
                mood_ids,
            })
        })
        .transpose()?;

    let response = client
        .create_product(CreateProductRequest {
            name,
            product_code: Some(product.product_code),
            description: Some(description),
            price_paise,
            category_id,
            sku: None,
            slug: product.slug,
            fabric: product.fabric,
            weave: product.weave,
            occasion: product.occasion,
            has_blouse_piece: product.has_blouse_piece,
            care_instructions: product.care_instructions.clone(),
            product_status_id,
            meta_title: product.meta_title,
            meta_description: product.meta_description,
            details,
            cost_price_paise: Some(cost_price_paise),
            max_per_order: product.max_per_order.map(i64::from),
        })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// `restrict_to_status_code`: not part of the client-settable `SearchProduct` input — set only
/// by the caller in query_root.rs (e.g. `Some("active")` for non-admin callers) to enforce a
/// status restriction the client cannot override by passing its own product_status_id.
#[instrument(skip_all)]
pub(crate) async fn search_product(
    search: SearchProduct,
    restrict_to_status_code: Option<&str>,
) -> Result<Vec<Product>, GqlError> {
    if restrict_to_status_code.is_some() && search.name_or_sku.is_some() {
        return Err(GqlError::new(
            "Search by SKU is available only to admins",
            crate::resolvers::error::Code::PermissionDenied,
        ));
    }
    // Invalid IDs must never silently remove the ID filter.
    let product_id = search
        .product_id
        .as_deref()
        .map(|value| parse_i64(value, "product id"))
        .transpose()?;
    if product_id.is_some_and(|id| id <= 0) {
        return Err(GqlError::new(
            "Invalid product id",
            crate::resolvers::error::Code::InvalidArgument,
        ));
    }
    if let Some(key) = search.url_key.as_deref() {
        if key.is_empty()
            || key.len() > 255
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err(GqlError::new(
                "Invalid product URL",
                crate::resolvers::error::Code::InvalidArgument,
            ));
        }
    }
    let mut client = connect_grpc_client().await?;

    let starting_price_paise = match search.starting_price_paise.as_ref() {
        Some(v) => {
            let parsed = parse_i64(v, "starting_price_paise")?;
            validate_non_negative_amount_paise(parsed, "starting_price_paise")?;
            Some(parsed)
        }
        None => None,
    };
    let ending_price_paise = match search.ending_price_paise.as_ref() {
        Some(v) => {
            let parsed = parse_i64(v, "ending_price_paise")?;
            validate_non_negative_amount_paise(parsed, "ending_price_paise")?;
            Some(parsed)
        }
        None => None,
    };
    if let (Some(min), Some(max)) = (starting_price_paise, ending_price_paise) {
        if min > max {
            return Err(GqlError::new(
                "starting_price_paise must be less than or equal to ending_price_paise",
                crate::resolvers::error::Code::InvalidArgument,
            ));
        }
    }

    let limit = crate::graphql_limits::cap_page_size(to_option_i64(search.limit));
    let response = client
        .search_product(SearchProductRequest {
            name: search.name,
            name_or_sku: search.name_or_sku,
            description: search.description,
            starting_price_paise,
            ending_price_paise,
            category_id: to_option_i64(search.category_id),
            product_id,
            url_key: search.url_key,
            limit,
            offset: to_option_i64(search.offset),
            fabric: search.fabric,
            weave: search.weave,
            occasion: search.occasion,
            product_status_id: to_option_i64(search.product_status_id),
            mood_id: to_option_i64(search.mood_id),
            product_status_code: restrict_to_status_code.map(|s| s.to_string()),
        })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn delete_product(product_id: String) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let product_id = parse_i64(&product_id, "product id")?;

    let response = client
        .delete_product(DeleteProductRequest { product_id })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// Soft delete — sets the product's status to "archived" (resolved server-side, never a
/// hardcoded id). Reversible, unlike `permanentlyDeleteProduct` below.
#[instrument(skip_all)]
pub(crate) async fn archive_product(product_id: String) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let product_id = parse_i64(&product_id, "product id")?;

    let response = client
        .archive_product(ArchiveProductRequest { product_id })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// Reverses `archiveProduct` — sets the product's status back to "active" (resolved
/// server-side, never a hardcoded id). Touches nothing else on the product.
#[instrument(skip_all)]
pub(crate) async fn activate_product(product_id: String) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let product_id = parse_i64(&product_id, "product id")?;

    let response = client
        .activate_product(ActivateProductRequest { product_id })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// Irreversible hard delete, distinct from `deleteProduct` above — see the proto/procedure doc
/// comments for the full cascade and the order-history safety check.
#[instrument(skip_all)]
pub(crate) async fn permanently_delete_product(
    product_id: String,
) -> Result<PermanentlyDeleteProductResult, GqlError> {
    let mut client = connect_grpc_client().await?;
    let product_id_i64 = parse_i64(&product_id, "product id")?;

    let response = client
        .permanently_delete_product(PermanentlyDeleteProductRequest {
            product_id: product_id_i64,
        })
        .await?
        .into_inner();

    Ok(PermanentlyDeleteProductResult {
        product_id: response.product_id.to_string(),
        name: response.name,
        variants_deleted: response.variants_deleted.to_string(),
        images_deleted: response.images_deleted.to_string(),
        images_purge_failed: response.images_purge_failed.to_string(),
    })
}

#[instrument(skip_all)]
pub(crate) async fn update_product(product: ProductMutation) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let price_paise = parse_i64(&product.price_paise, "price_paise")?;
    validate_amount_paise(price_paise, "price_paise")?;
    let cost_price_paise = parse_i64(&product.cost_price_paise, "cost_price_paise")?;
    validate_non_negative_amount_paise(cost_price_paise, "cost_price_paise")?;
    if let Some(ref slug) = product.slug {
        validate_sku_slug(slug, "slug")?;
    }
    if let Some(ref meta_title) = product.meta_title {
        validate_max_length(meta_title, "meta_title", MAX_META_TITLE_LEN)?;
    }
    if let Some(ref meta_description) = product.meta_description {
        validate_max_length(
            meta_description,
            "meta_description",
            MAX_META_DESCRIPTION_LEN,
        )?;
    }

    let product_status_id = product
        .product_status_id
        .as_ref()
        .and_then(|s| s.parse().ok());

    let response = client
        .update_product(UpdateProductRequest {
            name: product.name,
            product_code: product.product_code,
            description: Some(product.description),
            price_paise,
            cost_price_paise: Some(cost_price_paise),
            category_id: parse_i64(&product.category_id, "category id")?,
            product_id: to_i64(product.product_id),
            sku: None,
            slug: product.slug,
            fabric: product.fabric,
            weave: product.weave,
            occasion: product.occasion,
            has_blouse_piece: product.has_blouse_piece,
            care_instructions: product.care_instructions.clone(),
            product_status_id,
            meta_title: product.meta_title,
            meta_description: product.meta_description,
            max_per_order: product.max_per_order.map(i64::from),
        })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// Resolve product(s) for a variant (e.g. for cart/order detail line). Uses variant_id -> product_id.
#[instrument(skip_all)]
pub(crate) async fn get_products_for_variant(variant_id: &str) -> Result<Vec<Product>, GqlError> {
    let variant_id = parse_i64(variant_id, "variant id")?;
    let mut client = connect_grpc_client().await?;
    let variant_resp = client
        .search_product_variant(SearchProductVariantRequest {
            variant_id,
            product_id: None,
        })
        .await?;
    let items = variant_resp.into_inner().items;
    let product_ids: Vec<i64> = items.into_iter().map(|v| v.product_id).collect();
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    let resp = client
        .get_products_by_id(GetProductsByIdRequest { product_ids })
        .await?;
    Ok(resp
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// P2 Recommendations: fetch related products for a given product.
#[instrument(skip_all)]
pub(crate) async fn get_related_products(
    input: GetRelatedProducts,
) -> Result<Vec<Product>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let product_id = parse_i64(&input.product_id, "product_id")?;
    // Keep related-products pagination bounded like other list resolvers.
    let limit = crate::graphql_limits::cap_page_size(to_option_i64(input.limit));
    let resp = client
        .get_related_products(GetRelatedProductsRequest { product_id, limit })
        .await?;
    Ok(resp
        .into_inner()
        .items
        .into_iter()
        .map(convert::product_response_to_gql)
        .collect())
}

/// The stock rows of all these variants, in one call.
async fn inventory_of_variants(
    variant_ids: Vec<i64>,
) -> Result<Vec<InventoryItemResponse>, GqlError> {
    // Core reads an empty list as "no filter".
    if variant_ids.is_empty() {
        return Ok(vec![]);
    }
    let response = connect_grpc_client()
        .await?
        .search_inventory_item(SearchInventoryItemRequest {
            inventory_id: None,
            variant_id: None,
            variant_ids,
        })
        .await?;
    Ok(response.into_inner().items)
}

/// Compute total stock for a product as the sum of inventory quantities across all its variants.
#[instrument(skip_all)]
pub(crate) async fn get_stock_for_product(product_id: &str) -> Result<Option<String>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let product_id_i64 = parse_i64(product_id, "product id")?;

    let variants_resp = client
        .search_product_variant(SearchProductVariantRequest {
            variant_id: 0,
            product_id: Some(product_id_i64),
        })
        .await?;
    let variants = variants_resp.into_inner().items;
    let variant_ids: Vec<i64> = variants.into_iter().map(|v| v.variant_id).collect();

    if variant_ids.is_empty() {
        return Ok(None);
    }

    let inventory = inventory_of_variants(variant_ids).await?;
    let total: i64 = inventory.iter().map(|item| item.quantity_available).sum();

    if total == 0 {
        Ok(None)
    } else {
        Ok(Some(total.to_string()))
    }
}

fn select_stock_variants(
    variants: Vec<ProductVariantResponse>,
    include_all: bool,
) -> Vec<ProductVariantResponse> {
    let (mut sized, free): (Vec<_>, Vec<_>) =
        variants.into_iter().partition(|v| v.size_id.is_some());
    sized.extend(
        free.into_iter()
            .take(if include_all { usize::MAX } else { 1 }),
    );
    sized
}

/// The admin preview requests every variant, including separate free-size colors.
#[instrument(skip_all)]
pub(crate) async fn get_variant_stock_for_product(
    product_id: &str,
    include_all: bool,
) -> Result<Vec<ProductVariantStock>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let product_id_i64 = parse_i64(product_id, "product id")?;

    let variants_resp = client
        .search_product_variant(SearchProductVariantRequest {
            variant_id: 0,
            product_id: Some(product_id_i64),
        })
        .await?;
    let variants = select_stock_variants(variants_resp.into_inner().items, include_all);

    // Build size_id -> size_name map (fetch all sizes once)
    let sizes_resp = client.search_size(SearchSizeRequest { size_id: 0 }).await?;
    let size_names: std::collections::HashMap<i64, String> = sizes_resp
        .into_inner()
        .items
        .into_iter()
        .map(|s| (s.size_id, s.size_name))
        .collect();

    let mut out = Vec::new();
    let color_names: std::collections::HashMap<i64, String> = if include_all {
        client
            .search_color(SearchColorRequest { color_id: 0 })
            .await?
            .into_inner()
            .items
            .into_iter()
            .map(|c| (c.color_id, c.color_name))
            .collect()
    } else {
        std::collections::HashMap::new()
    };

    let inventory = inventory_of_variants(variants.iter().map(|v| v.variant_id).collect()).await?;

    for v in variants {
        let size_name = v
            .size_id
            .map(|id| {
                size_names
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| id.to_string())
            })
            .unwrap_or_else(|| "Free Size".to_string());

        let in_stock = || inventory.iter().filter(|i| i.variant_id == v.variant_id);
        let quantity: i32 = in_stock()
            .map(|i| i.quantity_available)
            .sum::<i64>()
            .clamp(0, i64::from(i32::MAX)) as i32;
        let reorder_level = in_stock()
            .map(|i| i.reorder_level)
            .sum::<i64>()
            .clamp(0, i64::from(i32::MAX)) as i32;

        out.push(ProductVariantStock {
            variant_id: v.variant_id.to_string(),
            color_id: v.color_id.map(|id| id.to_string()),
            color_name: v.color_id.and_then(|id| color_names.get(&id).cloned()),
            additional_price_paise: v.additional_price_paise.unwrap_or(0).to_string(),
            size_id: v.size_id.unwrap_or(0).to_string(),
            size_name,
            quantity,
            reorder_level,
        });
    }

    Ok(out)
}

/// Called only by the admin-authorized GraphQL query.
pub(crate) async fn admin_product_costs(
    product_ids: Vec<String>,
) -> Result<Vec<super::schema::AdminProductCost>, GqlError> {
    let ids = product_ids
        .iter()
        .map(|id| parse_i64(id, "product id"))
        .collect::<Result<Vec<_>, _>>()?;
    let mut client = connect_grpc_client().await?;
    let rows = client
        .get_admin_product_costs(proto::proto::core::GetAdminProductCostsRequest {
            product_ids: ids,
        })
        .await?
        .into_inner()
        .items;
    Ok(rows
        .into_iter()
        .map(|row| super::schema::AdminProductCost {
            product_id: row.product_id.to_string(),
            cost_price_paise: row.cost_price_paise.to_string(),
        })
        .collect())
}

#[cfg(test)]
mod variant_stock_tests {
    use super::*;

    #[tokio::test]
    async fn invalid_ids_cannot_turn_into_unfiltered_searches() {
        for id in [
            "folk-fusion",
            "",
            "0",
            "-1",
            "99999999999999999999999999999",
        ] {
            let result = search_product(
                SearchProduct {
                    product_id: Some(id.into()),
                    ..Default::default()
                },
                Some("active"),
            )
            .await;
            assert!(
                result.is_err(),
                "{id} must be rejected before opening a connection"
            );
        }
    }

    fn variants() -> Vec<ProductVariantResponse> {
        vec![
            ProductVariantResponse {
                variant_id: 1,
                size_id: None,
                color_id: Some(1),
                ..Default::default()
            },
            ProductVariantResponse {
                variant_id: 2,
                size_id: Some(32),
                ..Default::default()
            },
            ProductVariantResponse {
                variant_id: 3,
                size_id: None,
                color_id: Some(2),
                ..Default::default()
            },
        ]
    }

    #[test]
    fn admin_preview_includes_every_free_size_color() {
        assert_eq!(
            select_stock_variants(variants(), true)
                .iter()
                .map(|v| v.variant_id)
                .collect::<Vec<_>>(),
            vec![2, 1, 3]
        );
    }

    #[test]
    fn default_stock_keeps_the_existing_free_size_behavior() {
        assert_eq!(
            select_stock_variants(variants(), false)
                .iter()
                .map(|v| v.variant_id)
                .collect::<Vec<_>>(),
            vec![2, 1]
        );
    }
}
