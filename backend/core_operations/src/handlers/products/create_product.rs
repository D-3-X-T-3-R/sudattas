use crate::handlers::db_errors::{map_db_error_to_status, map_product_db_error_to_status};
use crate::handlers::{inventory, product_images, product_mood_mappings, product_variants};
use core_db_entities::entity::{product_images as image_rows, products};
use proto::proto::core::{
    ConfirmImageUploadRequest, CreateInventoryItemRequest, CreateProductMoodMappingRequest,
    CreateProductRequest, CreateProductVariantRequest, ProductCreationDetails, ProductResponse,
    ProductsResponse,
};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter,
};
use tonic::{Request, Response, Status};

pub async fn create_product(
    txn: &DatabaseTransaction,
    request: Request<CreateProductRequest>,
) -> Result<Response<ProductsResponse>, Status> {
    let req = request.into_inner();
    let occasion = req
        .occasion
        .as_deref()
        .map(crate::product_occasions::normalize)
        .transpose()
        .map_err(Status::invalid_argument)?;
    let cost_price_paise = super::product_costs::required_cost(req.cost_price_paise)
        .map_err(Status::invalid_argument)?;
    let sku = crate::product_sku::generate(
        req.category_id,
        i64::from(cost_price_paise),
        req.product_code
            .as_deref()
            .ok_or_else(|| Status::invalid_argument("Product code is required"))?,
    )
    .map_err(Status::invalid_argument)?;
    if let Some(details) = &req.details {
        verify_uploaded_images(txn, details).await?;
    }
    let max_per_order = crate::order_limits::to_save(req.max_per_order)?.flatten();
    let product = products::ActiveModel {
        product_id: ActiveValue::NotSet,
        name: ActiveValue::Set(req.name),
        description: ActiveValue::Set(req.description),
        category_id: ActiveValue::Set(req.category_id),
        sku: ActiveValue::Set(Some(sku)),
        slug: req
            .slug
            .map(|s| ActiveValue::Set(Some(s)))
            .unwrap_or(ActiveValue::NotSet),
        price_paise: ActiveValue::Set(req.price_paise as i32),
        cost_price_paise: ActiveValue::Set(cost_price_paise),
        fabric: req
            .fabric
            .map(|s| ActiveValue::Set(Some(crate::catalog_labels::normalize_label(&s))))
            .unwrap_or(ActiveValue::NotSet),
        weave: req
            .weave
            .map(|s| ActiveValue::Set(Some(crate::catalog_labels::normalize_label(&s))))
            .unwrap_or(ActiveValue::NotSet),
        occasion: occasion
            .map(ActiveValue::Set)
            .unwrap_or(ActiveValue::NotSet),
        has_blouse_piece: req
            .has_blouse_piece
            .map(|b| ActiveValue::Set(Some(if b { 1 } else { 0 })))
            .unwrap_or(ActiveValue::NotSet),
        care_instructions: req
            .care_instructions
            .map(|s| ActiveValue::Set(Some(s)))
            .unwrap_or(ActiveValue::NotSet),
        product_status_id: req
            .product_status_id
            .map(|id| ActiveValue::Set(Some(id)))
            .unwrap_or(ActiveValue::NotSet),
        meta_title: req
            .meta_title
            .map(|s| ActiveValue::Set(Some(s)))
            .unwrap_or(ActiveValue::NotSet),
        meta_description: req
            .meta_description
            .map(|s| ActiveValue::Set(Some(s)))
            .unwrap_or(ActiveValue::NotSet),
        max_per_order: ActiveValue::Set(max_per_order),
        created_at: ActiveValue::NotSet,
        updated_at: ActiveValue::NotSet,
    };
    match product.insert(txn).await {
        Ok(model) => {
            if let Some(details) = req.details {
                save_details(txn, model.product_id, details).await?;
            }
            let price_paise = model.price_paise as i64;
            let response = ProductsResponse {
                items: vec![ProductResponse {
                    name: model.name,
                    product_id: model.product_id,
                    description: model.description,
                    price_paise,
                    category_id: model.category_id,
                    sku: model.sku,
                    slug: model.slug,
                    fabric: model.fabric,
                    weave: model.weave,
                    occasion: model.occasion,
                    has_blouse_piece: model.has_blouse_piece.map(|v| v != 0),
                    care_instructions: model.care_instructions,
                    product_status_id: model.product_status_id,
                    meta_title: model.meta_title,
                    meta_description: model.meta_description,
                    max_per_order: model.max_per_order.map(i64::from),
                }],
            };
            Ok(Response::new(response))
        }
        Err(e) => Err(map_product_db_error_to_status(e)),
    }
}

async fn verify_uploaded_images(
    txn: &DatabaseTransaction,
    details: &ProductCreationDetails,
) -> Result<(), Status> {
    if details.image_keys.is_empty() {
        return Err(Status::invalid_argument(
            "At least one uploaded product photo is required",
        ));
    }
    let (_, _, public_url) = product_images::r2_client::build_r2_client()
        .ok_or_else(|| Status::failed_precondition("R2 is not configured"))?;
    let mut seen = std::collections::HashSet::new();
    for key in &details.image_keys {
        let name = key
            .strip_prefix(product_images::get_presigned_upload_url::NEW_PRODUCT_IMAGE_PREFIX)
            .ok_or_else(|| Status::invalid_argument("Invalid new product photo key"))?;
        let (id, extension) = name.split_once('.').unwrap_or((name, ""));
        if id.len() != 32
            || !id.bytes().all(|ch| ch.is_ascii_hexdigit())
            || extension.len() > 12
            || !extension.bytes().all(|ch| ch.is_ascii_alphanumeric())
            || !seen.insert(key)
        {
            return Err(Status::invalid_argument(
                "Invalid or duplicate new product photo key",
            ));
        }
        let url = format!("{}/{}", public_url.trim_end_matches('/'), key);
        if image_rows::Entity::find()
            .filter(image_rows::Column::Url.eq(url))
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
            .is_some()
        {
            return Err(Status::already_exists("A selected photo is already linked to a product. Check the product list before retrying."));
        }
        product_images::photo_rules::check_stored_photo(key).await?;
    }
    Ok(())
}

async fn save_details(
    txn: &DatabaseTransaction,
    product_id: i64,
    details: ProductCreationDetails,
) -> Result<(), Status> {
    for (index, key) in details.image_keys.into_iter().enumerate() {
        product_images::confirm_image_upload(
            txn,
            Request::new(ConfirmImageUploadRequest {
                product_id,
                key,
                display_order: Some(index as i32),
                alt_text: None,
                url: None,
            }),
        )
        .await?;
    }
    for variant in details.variants {
        if variant.quantity_available < 0 || variant.reorder_level < 0 {
            return Err(Status::invalid_argument(
                "Stock and reorder level must be non-negative",
            ));
        }
        let response = product_variants::create_product_variant(
            txn,
            Request::new(CreateProductVariantRequest {
                product_id,
                size_id: Some(variant.size_id),
                color_id: variant.color_id,
                additional_price_paise: variant.additional_price_paise,
            }),
        )
        .await?;
        let variant_id = response
            .into_inner()
            .items
            .first()
            .ok_or_else(|| Status::internal("Variant was not created"))?
            .variant_id;
        inventory::create_inventory_item(
            txn,
            Request::new(CreateInventoryItemRequest {
                variant_id,
                quantity_available: variant.quantity_available,
                reorder_level: variant.reorder_level,
            }),
        )
        .await?;
    }
    for mood_id in details.mood_ids {
        product_mood_mappings::create_product_mood_mapping(
            txn,
            Request::new(CreateProductMoodMappingRequest {
                product_id,
                mood_id,
            }),
        )
        .await?;
    }
    Ok(())
}
