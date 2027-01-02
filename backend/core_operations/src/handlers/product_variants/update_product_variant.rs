use super::ensure_no_duplicate_variant;
use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::{order_details, product_variants};
use proto::proto::core::{
    ProductVariantResponse, ProductVariantsResponse, UpdateProductVariantRequest,
};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter,
};
use tonic::{Request, Response, Status};

/// The size or colour to save: the one that was sent, none if it must be removed, or else the one
/// it has now.
#[allow(clippy::result_large_err)]
fn changed(
    sent: Option<i64>,
    clear: Option<bool>,
    current: Option<i64>,
) -> Result<Option<i64>, Status> {
    match (sent, clear.unwrap_or(false)) {
        (Some(_), true) => Err(Status::invalid_argument(
            "A size or colour cannot be set and removed at the same time",
        )),
        (None, true) => Ok(None),
        (sent, false) => Ok(sent.or(current)),
    }
}

pub async fn update_product_variant(
    txn: &DatabaseTransaction,
    request: Request<UpdateProductVariantRequest>,
) -> Result<Response<ProductVariantsResponse>, Status> {
    let req = request.into_inner();
    let additional_price = super::checked_extra_price(req.additional_price_paise)?;

    let existing = product_variants::Entity::find_by_id(req.variant_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| {
            Status::not_found(format!(
                "ProductVariant with ID {} not found",
                req.variant_id
            ))
        })?;

    let resolved_product_id = req.product_id.unwrap_or(existing.product_id);
    let resolved_size_id = changed(req.size_id, req.clear_size, existing.size_id)?;
    let resolved_color_id = changed(req.color_id, req.clear_color, existing.color_id)?;
    // Orders show the product of the variant that was bought.
    if resolved_product_id != existing.product_id
        && order_details::Entity::find()
            .filter(order_details::Column::VariantId.eq(existing.variant_id))
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
            .is_some()
    {
        return Err(Status::failed_precondition(
            "This size has been ordered, so it cannot be moved to another product",
        ));
    }
    ensure_no_duplicate_variant(
        txn,
        resolved_product_id,
        resolved_size_id,
        resolved_color_id,
        Some(existing.variant_id),
    )
    .await?;

    let model = product_variants::ActiveModel {
        variant_id: ActiveValue::Set(existing.variant_id),
        product_id: ActiveValue::Set(resolved_product_id),
        size_id: ActiveValue::Set(resolved_size_id),
        color_id: ActiveValue::Set(resolved_color_id),
        additional_price: ActiveValue::Set(additional_price.or(existing.additional_price)),
    };

    match model.update(txn).await {
        Ok(updated) => Ok(Response::new(ProductVariantsResponse {
            items: vec![ProductVariantResponse {
                variant_id: updated.variant_id,
                product_id: updated.product_id,
                size_id: updated.size_id,
                color_id: updated.color_id,
                additional_price_paise: updated.additional_price.map(i64::from),
            }],
        })),
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
