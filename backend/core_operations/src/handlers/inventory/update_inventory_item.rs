use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::inventory;
use proto::proto::core::{
    InventoryItemResponse, InventoryItemsResponse, UpdateInventoryItemRequest,
};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait,
    QuerySelect,
};
use tonic::{Request, Response, Status};

pub async fn update_inventory_item(
    txn: &DatabaseTransaction,
    request: Request<UpdateInventoryItemRequest>,
) -> Result<Response<InventoryItemsResponse>, Status> {
    let req = request.into_inner();
    super::check_not_negative([req.quantity_available, req.reorder_level])?;

    // Lock the row for the duration of this transaction so a concurrent checkout decrement
    // (which also locks the row FOR UPDATE before writing) can't be read-modify-write clobbered
    // by this admin update computing its new values from a stale snapshot.
    let existing = inventory::Entity::find_by_id(req.inventory_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| {
            Status::not_found(format!(
                "Inventory item with ID {} not found",
                req.inventory_id
            ))
        })?;

    // Forms send the stock they showed when they were opened, and pieces may have sold since.
    let current = existing.quantity_available.unwrap_or(0);
    let quantity_available = match (req.quantity_available, req.expected_quantity_available) {
        (Some(new), Some(seen)) if new == seen => existing.quantity_available,
        (Some(_), Some(seen)) if current != seen => {
            return Err(Status::failed_precondition(format!(
                "Stock changed from {seen} to {current} while you were editing. Reload and enter the stock again"
            )));
        }
        (new, _) => new.or(existing.quantity_available),
    };

    let model = inventory::ActiveModel {
        inventory_id: ActiveValue::Set(existing.inventory_id),
        variant_id: ActiveValue::Set(req.variant_id.or(existing.variant_id)),
        quantity_available: ActiveValue::Set(quantity_available),
        reorder_level: ActiveValue::Set(req.reorder_level.or(existing.reorder_level)),
        quantity_reserved: ActiveValue::Set(existing.quantity_reserved),
        updated_at: ActiveValue::NotSet,
    };

    match model.update(txn).await {
        Ok(updated) => Ok(Response::new(InventoryItemsResponse {
            items: vec![InventoryItemResponse {
                inventory_id: updated.inventory_id,
                variant_id: updated.variant_id.unwrap_or(0),
                quantity_available: updated.quantity_available.unwrap_or(0),
                reorder_level: updated.reorder_level.unwrap_or(0),
            }],
        })),
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
