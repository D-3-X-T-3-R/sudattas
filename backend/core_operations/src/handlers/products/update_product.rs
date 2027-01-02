use crate::handlers::db_errors::map_product_db_error_to_status;
use core_db_entities::entity::products;
use proto::proto::core::{ProductResponse, ProductsResponse, UpdateProductRequest};
use sea_orm::{ActiveModelTrait, ActiveValue, DatabaseTransaction};
use tonic::{Request, Response, Status};

pub async fn update_product(
    txn: &DatabaseTransaction,
    request: Request<UpdateProductRequest>,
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
    let max_per_order = crate::order_limits::to_save(req.max_per_order)?;
    let sku = crate::product_sku::for_update(
        txn,
        req.product_id,
        req.category_id,
        i64::from(cost_price_paise),
        req.product_code.as_deref(),
    )
    .await?;

    let products = products::ActiveModel {
        name: ActiveValue::Set(req.name),
        description: ActiveValue::Set(req.description),
        product_id: ActiveValue::Set(req.product_id),
        category_id: ActiveValue::Set(req.category_id),
        sku,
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
        max_per_order: max_per_order
            .map(ActiveValue::Set)
            .unwrap_or(ActiveValue::NotSet),
        created_at: ActiveValue::NotSet,
        updated_at: ActiveValue::NotSet,
    };
    match products.update(txn).await {
        Ok(model) => {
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
