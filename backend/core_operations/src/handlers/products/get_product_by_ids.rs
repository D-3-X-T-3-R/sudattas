use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::products;
use proto::proto::core::{GetProductsByIdRequest, ProductResponse, ProductsResponse};
use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

pub async fn get_products_by_id(
    txn: &DatabaseTransaction,
    request: Request<GetProductsByIdRequest>,
) -> Result<Response<ProductsResponse>, Status> {
    let req = request.into_inner();

    match products::Entity::find()
        .filter(products::Column::ProductId.is_in(req.product_ids))
        .all(txn)
        .await
    {
        Ok(models) => {
            let items = models
                .into_iter()
                .map(|model| {
                    let price_paise = model.price_paise as i64;
                    ProductResponse {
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
                    }
                })
                .collect();

            let response = ProductsResponse { items };
            Ok(Response::new(response))
        }
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
