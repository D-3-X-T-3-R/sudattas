use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::shipments::create_shipment::model_to_response;
use core_db_entities::entity::shipments;
use proto::proto::core::{GetShipmentRequest, ShipmentsResponse};
use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QueryTrait};
use tonic::{Request, Response, Status};

pub async fn get_shipment(
    txn: &DatabaseTransaction,
    request: Request<GetShipmentRequest>,
) -> Result<Response<ShipmentsResponse>, Status> {
    let req = request.into_inner();

    if req.shipment_id.is_none() && req.order_id.is_none() {
        return Err(Status::invalid_argument(
            "Either shipment_id or order_id must be set",
        ));
    }

    // Both apply when both are set: the caller may have been checked against the order only.
    let query = shipments::Entity::find()
        .apply_if(req.shipment_id, |q, v| {
            q.filter(shipments::Column::ShipmentId.eq(v))
        })
        .apply_if(req.order_id, |q, v| {
            q.filter(shipments::Column::OrderId.eq(v))
        });

    let results = query.all(txn).await.map_err(map_db_error_to_status)?;
    let items = results.into_iter().map(model_to_response).collect();
    Ok(Response::new(ShipmentsResponse { items }))
}
