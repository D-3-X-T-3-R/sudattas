use core_db_entities::entity::cart;
use proto::proto::core::{CartItemResponse, CartItemsResponse};
use sea_orm::DatabaseTransaction;
use tonic::{Response, Status};

/// The bag as customers see it, with the items marked that can no longer be ordered.
async fn cart_items_response(
    txn: &DatabaseTransaction,
    items: Vec<cart::Model>,
) -> Result<Response<CartItemsResponse>, Status> {
    let variant_ids: Vec<i64> = items.iter().map(|item| item.variant_id).collect();
    let withheld = crate::product_state::withheld_variants(txn, &variant_ids).await?;
    let items = items
        .into_iter()
        .map(|item| CartItemResponse {
            cart_id: item.cart_id,
            user_id: item.user_id.unwrap_or(0),
            variant_id: item.variant_id,
            quantity: item.quantity,
            unavailable: withheld.contains(&item.variant_id),
        })
        .collect();
    Ok(Response::new(CartItemsResponse { items }))
}

pub mod create_cart_item;
pub use create_cart_item::*;

pub mod delete_cart_item;
pub use delete_cart_item::*;

pub mod enqueue_abandoned_cart;
pub use enqueue_abandoned_cart::*;

pub mod get_cart_items;
pub use get_cart_items::*;

pub mod merge_cart;
pub use merge_cart::*;

pub mod update_cart_item;
pub use update_cart_item::*;
