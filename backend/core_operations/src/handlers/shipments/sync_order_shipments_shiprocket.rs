//! Poll Shiprocket track-by-AWB for all shipments on an order (customer refresh / cron).

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::shipments::apply_shiprocket_scan::{
    latest_scan_time, record_courier_update, CourierUpdate,
};
use crate::handlers::shipments::create_shipment::model_to_response;
use crate::integrations::shiprocket::{
    track_shipment_by_awb, ShiprocketError, ShiprocketTrackingSnapshot,
};
use core_db_entities::entity::shipments;
use proto::proto::core::{ShipmentResponse, SyncOrderShipmentsFromShiprocketResponse};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, TransactionTrait};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tonic::{Response, Status};
use tracing::warn;

/// Webhooks bring news at once and every parcel is checked hourly, so a customer who keeps
/// refreshing the order page gains nothing by asking Shiprocket more often.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);

/// Whether Shiprocket may be asked about this order now. If so, that counts as asking.
fn may_ask_now(order_id: i64) -> bool {
    static ASKED: OnceLock<Mutex<HashMap<i64, Instant>>> = OnceLock::new();
    let asked = ASKED.get_or_init(Mutex::default).lock();
    let mut asked = asked.unwrap_or_else(PoisonError::into_inner);
    asked.retain(|_, at| at.elapsed() < ASK_AGAIN_AFTER);
    if asked.contains_key(&order_id) {
        return false;
    }
    asked.insert(order_id, Instant::now());
    true
}

/// Records what a tracking lookup found, with the same effect as the webhook.
pub(crate) async fn record_lookup(
    db: &DatabaseConnection,
    shipment_id: i64,
    found: ShiprocketTrackingSnapshot,
) -> Result<shipments::Model, Status> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    let update = CourierUpdate {
        status_id: found.status_id,
        label: found.status_label,
        at: latest_scan_time(found.scan_events.as_ref()),
        scans: found.scan_events,
    };
    let updated = record_courier_update(&txn, shipment_id, update).await?;
    txn.commit().await.map_err(map_db_error_to_status)?;
    Ok(updated)
}

/// What the order page shows: fresh from Shiprocket, or as saved if it was asked just now.
pub async fn refresh_order_shipments(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<Response<SyncOrderShipmentsFromShiprocketResponse>, Status> {
    if may_ask_now(order_id) {
        return sync_order_shipments_from_shiprocket(db, order_id).await;
    }
    let saved = shipments::Entity::find()
        .filter(shipments::Column::OrderId.eq(order_id))
        .all(db)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(Response::new(SyncOrderShipmentsFromShiprocketResponse {
        items: saved.into_iter().map(model_to_response).collect(),
    }))
}

/// Asks Shiprocket about each parcel of the order. A parcel whose lookup fails stays as saved.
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
            Err(error) => {
                warn!(order_id, shipment_id = s.shipment_id, %error, "parcel lookup failed");
                items.push(model_to_response(s));
                continue;
            }
        };
        match record_lookup(db, s.shipment_id, snap).await {
            Ok(updated) => items.push(model_to_response(updated)),
            Err(error) => {
                warn!(order_id, shipment_id = s.shipment_id, %error, "could not record a parcel lookup");
                items.push(model_to_response(s));
            }
        }
    }

    Ok(Response::new(SyncOrderShipmentsFromShiprocketResponse {
        items,
    }))
}
