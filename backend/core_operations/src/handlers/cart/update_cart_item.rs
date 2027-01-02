use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::cart;
use proto::proto::core::{CartItemsResponse, UpdateCartItemRequest};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter,
};
use tonic::{Request, Response, Status};

pub async fn update_cart_item(
    txn: &DatabaseTransaction,
    request: Request<UpdateCartItemRequest>,
) -> Result<Response<CartItemsResponse>, Status> {
    let req = request.into_inner();

    let owner_filter = match (req.user_id, req.session_id.as_deref()) {
        (Some(uid), _) => cart::Column::UserId.eq(uid),
        (_, Some(sid)) => cart::Column::SessionId.eq(sid),
        (None, None) => {
            return Err(Status::invalid_argument(
                "Either user_id or session_id must be set",
            ));
        }
    };

    let existing = cart::Entity::find_by_id(req.cart_id)
        .filter(owner_filter)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?;

    let Some(existing) = existing else {
        return Err(Status::not_found(format!(
            "Cart item {} not found",
            req.cart_id
        )));
    };

    crate::order_limits::check_bag(
        txn,
        (existing.user_id, existing.session_id.as_deref()),
        Some(&existing),
        req.variant_id,
        req.quantity,
    )
    .await?;

    let mut model: cart::ActiveModel = existing.into();
    model.variant_id = ActiveValue::Set(req.variant_id);
    model.quantity = ActiveValue::Set(req.quantity);

    let updated = model.update(txn).await.map_err(map_db_error_to_status)?;
    super::cart_items_response(txn, vec![updated]).await
}
