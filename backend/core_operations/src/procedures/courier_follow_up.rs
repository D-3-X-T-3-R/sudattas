//! Looks after parcels that Shiprocket has gone quiet about.
//!
//! Shiprocket does not send a failed webhook again, so we ask it about every parcel that is still
//! on its way. Some statuses may also stay as they are for good; an admin is told about those.

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::shipments::logistics_workflow::{
    alert_shipment_problem, lock_order_status, record_event, COURIER_WAITING,
};
use crate::handlers::shipments::sync_order_shipments_shiprocket::record_lookup;
use crate::integrations::shiprocket::{track_shipment_by_awb, ShiprocketError};
use crate::integrations::shiprocket_status::{
    may_stay_unresolved, shiprocket_status_label_for_id, FINAL_STATUSES,
};
use chrono::{Duration, Utc};
use core_db_entities::entity::sea_orm_active_enums::ShipmentStatus;
use core_db_entities::entity::shipments;
use sea_orm::{
    sea_query::LockType, ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait,
    ExprTrait, QueryFilter, QueryOrder, QuerySelect, Statement, TransactionTrait,
};
use tonic::Status;
use tracing::warn;

/// Nothing still moves after this long; the tracking number was probably never Shiprocket's.
const STOP_ASKING_AFTER_DAYS: i64 = 90;
/// Our own limit, not Shiprocket's.
const STUCK_AFTER_HOURS: i64 = 48;
const STUCK_TOLD: &str = "courier_waiting_alert";

/// Asks Shiprocket about the next `batch` parcels after the shipment `after`, and records what it
/// says as if the webhook had arrived. Returns where the next run continues; 0 is the beginning.
pub async fn check_parcels(db: &DatabaseConnection, after: i64, batch: u64) -> Result<i64, Status> {
    let parcels = shipments::Entity::find()
        .filter(shipments::Column::ShipmentId.gt(after))
        .filter(shipments::Column::AwbCode.ne(""))
        .filter(shipments::Column::ShipmentStatus.is_not_in([
            ShipmentStatus::Delivered,
            ShipmentStatus::Cancelled,
            ShipmentStatus::RtoDelivered,
        ]))
        .filter(
            shipments::Column::ShiprocketStatusId
                .is_null()
                .or(shipments::Column::ShiprocketStatusId.is_not_in(FINAL_STATUSES)),
        )
        .filter(
            shipments::Column::CreatedAt.gt(Utc::now() - Duration::days(STOP_ASKING_AFTER_DAYS)),
        )
        .order_by_asc(shipments::Column::ShipmentId)
        .limit(batch)
        .all(db)
        .await
        .map_err(map_db_error_to_status)?;
    let full = u64::try_from(parcels.len()).is_ok_and(|n| n >= batch);
    let next = parcels.last().filter(|_| full).map_or(0, |p| p.shipment_id);

    for parcel in parcels {
        let awb = parcel.awb_code.as_deref().unwrap_or_default();
        let found = match track_shipment_by_awb(awb).await {
            Ok(found) => found,
            Err(error @ ShiprocketError::TrackFailed(_)) => {
                warn!(order_id = parcel.order_id, %error, "parcel check failed");
                continue;
            }
            // Not about this parcel: signing in or the connection fails for all of them.
            Err(error) => {
                warn!(%error, "parcel checks stopped; the next run continues after this one");
                return Ok(parcel.shipment_id);
            }
        };
        if let Err(error) = record_lookup(db, parcel.shipment_id, found).await {
            warn!(order_id = parcel.order_id, %error, "could not record a parcel check");
        }
    }
    Ok(next)
}

/// Tells an admin once about each parcel that has been stuck for 48 hours. Changes nothing else.
/// Returns how many alerts were written.
pub async fn alert_about_stuck_parcels(db: &DatabaseConnection) -> Result<u64, Status> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT s.shipment_id, s.order_id, e.since IS NOT NULL AS noted
               FROM Shipments s
               LEFT JOIN (
                   SELECT order_id,
                          MAX(CASE WHEN event_type = ? THEN created_at END) AS since,
                          MAX(CASE WHEN event_type = ? THEN created_at END) AS told
                   FROM OrderEvents
                   WHERE event_type IN (?, ?)
                   GROUP BY order_id
               ) e ON e.order_id = s.order_id
               WHERE (s.shiprocket_status_id IN (16, 45, 76, 93)
                      OR s.logistics_status = 'cancel_requested')
                 AND s.shipment_status NOT IN ('delivered', 'cancelled', 'rto_delivered')
                 AND (e.since IS NULL
                      OR (e.since <= DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? HOUR)
                          AND (e.told IS NULL OR e.told < e.since)))
               ORDER BY s.shipment_id
               LIMIT 100"#,
            [
                COURIER_WAITING.into(),
                STUCK_TOLD.into(),
                COURIER_WAITING.into(),
                STUCK_TOLD.into(),
                STUCK_AFTER_HOURS.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    let mut told = 0;
    for row in rows {
        let order_id: i64 = row
            .try_get("", "order_id")
            .map_err(map_db_error_to_status)?;
        let shipment_id: i64 = row
            .try_get("", "shipment_id")
            .map_err(map_db_error_to_status)?;
        let noted: i64 = row.try_get("", "noted").map_err(map_db_error_to_status)?;
        match follow_up_stuck_parcel(db, order_id, shipment_id, noted != 0).await {
            Ok(true) => told += 1,
            Ok(false) => {}
            Err(error) => warn!(order_id, %error, "could not report a stuck parcel"),
        }
    }
    Ok(told)
}

/// Starts the 48 hours if nothing was noted yet; otherwise they are over, and an admin is told.
async fn follow_up_stuck_parcel(
    db: &DatabaseConnection,
    order_id: i64,
    shipment_id: i64,
    noted: bool,
) -> Result<bool, Status> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    lock_order_status(&txn, order_id).await?;
    let parcel = shipments::Entity::find_by_id(shipment_id)
        .lock(LockType::Update)
        .one(&txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Shipment not found"))?;
    let status = parcel
        .shiprocket_status_id
        .filter(|id| may_stay_unresolved(*id));
    if status.is_none() && parcel.logistics_status.as_deref() != Some("cancel_requested") {
        return Ok(false); // It moved on meanwhile.
    }
    let label = status.map_or_else(
        || "Cancellation Requested".to_string(),
        shiprocket_status_label_for_id,
    );
    if !noted {
        record_event(&txn, order_id, COURIER_WAITING, &label).await?;
        txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(false);
    }
    let advice = if matches!(status, Some(76 | 93)) {
        "Nothing was changed or refunded. Ask Shiprocket about the parcel and contact the customer. \
         To end the order, press \"Cancel order\" on the order page; the refund follows once \
         Shiprocket confirms it."
    } else {
        "Shiprocket has not confirmed that this parcel is cancelled, so nothing was refunded. Check \
         it in Shiprocket. If you want the order cancelled and it still looks open, press \
         \"Cancel order\" on the order page."
    };
    let title = format!("{label} for {STUCK_AFTER_HOURS} hours");
    record_event(&txn, order_id, STUCK_TOLD, &title).await?;
    let awb = parcel.awb_code.as_deref().unwrap_or_default();
    alert_shipment_problem(&txn, order_id, &title, awb, advice).await?;
    txn.commit().await.map_err(map_db_error_to_status)?;
    Ok(true)
}
