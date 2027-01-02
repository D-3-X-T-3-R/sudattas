use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::cart;
use proto::proto::core::{CartItemsResponse, GetCartItemsRequest};
use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

pub async fn get_cart_items(
    txn: &DatabaseTransaction,
    request: Request<GetCartItemsRequest>,
) -> Result<Response<CartItemsResponse>, Status> {
    let req = request.into_inner();

    let filter = match (req.user_id, req.session_id.as_deref()) {
        (Some(uid), _) => cart::Column::UserId.eq(uid),
        (_, Some(sid)) => cart::Column::SessionId.eq(sid),
        (None, None) => {
            return Err(Status::invalid_argument(
                "Either user_id or session_id must be set",
            ));
        }
    };

    let items = cart::Entity::find()
        .filter(filter)
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    super::cart_items_response(txn, items).await
}
