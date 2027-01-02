use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::inventory;
use proto::proto::core::{
    InventoryItemResponse, InventoryItemsResponse, SearchInventoryItemRequest,
};
use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

pub async fn search_inventory_item(
    txn: &DatabaseTransaction,
    request: Request<SearchInventoryItemRequest>,
) -> Result<Response<InventoryItemsResponse>, Status> {
    let req = request.into_inner();

    let mut query = inventory::Entity::find();
    if let Some(inventory_id) = req.inventory_id {
        if inventory_id != 0 {
            query = query.filter(inventory::Column::InventoryId.eq(inventory_id));
        }
    }
    if let Some(variant_id) = req.variant_id {
        query = query.filter(inventory::Column::VariantId.eq(variant_id));
    }
    if !req.variant_ids.is_empty() {
        query = query.filter(inventory::Column::VariantId.is_in(req.variant_ids));
    }

    match query.all(txn).await {
        Ok(models) => {
            let items = models
                .into_iter()
                .map(|m| InventoryItemResponse {
                    inventory_id: m.inventory_id,
                    variant_id: m.variant_id.unwrap_or(0),
                    quantity_available: m.quantity_available.unwrap_or(0),
                    reorder_level: m.reorder_level.unwrap_or(0),
                })
                .collect();
            Ok(Response::new(InventoryItemsResponse { items }))
        }
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
