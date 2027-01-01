//! Poll Shiprocket track-by-AWB for all shipments on an order (customer refresh / cron).

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::shipments::apply_shiprocket_scan::{
    latest_scan_time, record_courier_update, CourierUpdate,
};
use crate::handlers::shipments::create_shipment::model_to_response;
use crate::integrations::shiprocket::{track_shipment_by_awb, ShiprocketError};
use core_db_entities::entity::shipments;
use proto::proto::core::{ShipmentResponse, SyncOrderShipmentsFromShiprocketResponse};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, TransactionTrait};
use tonic::{Response, Status};

pub async fn sync_order_shipments_from_shiprocket(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<Response<SyncOrderShipmentsFromShiprocketResponse>, Status> {
    let rows = shipments::Entity::find()
        .filter(shipments::Column::OrderId.eq(order_id))
        .all(db)
        .await
        .map_err(map_db_error_to_status)?;

    let mut items: Vec<ShipmentResponse> = Vec::new();
    for s in rows {
        let awb = match s
            .awb_code
            .as_deref()
            .map(str::trim)
            .filter(|x| !x.is_empty())
        {
            Some(a) => a,
            None => {
                items.push(model_to_response(s));
                continue;
            }
        };
        let snap = match track_shipment_by_awb(awb).await {
            Ok(snap) => snap,
            Err(ShiprocketError::NotConfigured) => {
                items.push(model_to_response(s));
                continue;
            }
            Err(e) => return Err(Status::failed_precondition(e.to_string())),
        };
        let txn = db.begin().await.map_err(map_db_error_to_status)?;
        let update = CourierUpdate {
            status_id: snap.status_id,
            label: snap.status_label,
            at: latest_scan_time(snap.scan_events.as_ref()),
            scans: snap.scan_events,
        };
        let updated = record_courier_update(&txn, s.shipment_id, update).await?;
        txn.commit().await.map_err(map_db_error_to_status)?;
        items.push(model_to_response(updated));
    }

    Ok(Response::new(SyncOrderShipmentsFromShiprocketResponse {
        items,
    }))
}
