use crate::handlers::db_errors::map_db_error_to_status;
use chrono::Utc;
use core_db_entities::entity::wishlist;
use proto::proto::core::{AddWishlistItemRequest, WishlistItemResponse, WishlistItemsResponse};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter,
    SqlErr,
};
use tonic::{Request, Response, Status};

/// Adding a product that is already there, for example with a double click, returns the entry that
/// exists.
pub async fn add_wishlist_item(
    txn: &DatabaseTransaction,
    request: Request<AddWishlistItemRequest>,
) -> Result<Response<WishlistItemsResponse>, Status> {
    let req = request.into_inner();
    let product = wishlist::ActiveModel {
        wishlist_id: ActiveValue::NotSet,
        user_id: ActiveValue::Set(Some(req.user_id)),
        product_id: ActiveValue::Set(Some(req.product_id)),
        date_added: ActiveValue::Set(Utc::now()),
    };
    let saved = match product.insert(txn).await {
        Ok(model) => model,
        Err(e) if matches!(e.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) => {
            wishlist::Entity::find()
                .filter(wishlist::Column::UserId.eq(req.user_id))
                .filter(wishlist::Column::ProductId.eq(req.product_id))
                .one(txn)
                .await
                .map_err(map_db_error_to_status)?
                .ok_or_else(|| map_db_error_to_status(e))?
        }
        Err(e) => return Err(map_db_error_to_status(e)),
    };
    Ok(Response::new(WishlistItemsResponse {
        items: vec![WishlistItemResponse {
            wishlist_id: saved.wishlist_id,
            product_id: req.product_id,
            user_id: req.user_id,
            date_added: saved.date_added.to_string(),
        }],
    }))
}
