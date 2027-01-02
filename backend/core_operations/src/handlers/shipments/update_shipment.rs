use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::shipments::create_shipment::model_to_response;
use crate::handlers::shipments::logistics_workflow::{lock_order_status, order_is_closed};
use crate::handlers::shipments::shipment_status_parse::parse_shipment_status_str;
use crate::integrations::shiprocket_status::{
    map_shiprocket_id_to_shipment_status, shiprocket_status_label_for_id,
};
use chrono::Utc;
use core_db_entities::entity::sea_orm_active_enums::ShipmentStatus;
use core_db_entities::entity::shipments;
use proto::proto::core::{ShipmentsResponse, UpdateShipmentRequest};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, DatabaseTransaction, DbBackend, EntityTrait,
    IntoActiveModel, Statement,
};
use tonic::{Request, Response, Status as TonicStatus};

/// A different tracking number means the order was booked again: what the courier said about the
/// old parcel does not apply to the new one.
async fn start_new_parcel(
    txn: &DatabaseTransaction,
    order_id: i64,
    model: &mut shipments::ActiveModel,
) -> Result<(), TonicStatus> {
    let order_status = lock_order_status(txn, order_id).await?;
    if order_is_closed(&order_status) || order_status == "cancel_pending_logistics" {
        return Err(TonicStatus::failed_precondition(
            "This order is cancelled, so it cannot get a new tracking number",
        ));
    }
    if order_status == "delivered" {
        // Nothing is left to ship; only the number is corrected.
        return Ok(());
    }
    model.shipment_status = ActiveValue::Set(ShipmentStatus::AwbAssigned);
    model.shiprocket_status_id = ActiveValue::Set(None);
    model.shiprocket_status_label = ActiveValue::Set(None);
    model.tracking_events = ActiveValue::Set(None);
    model.delivered_at = ActiveValue::Set(None);
    model.pickup_scheduled_for = ActiveValue::Set(None);
    model.logistics_status = ActiveValue::Set(Some("booked".to_string()));
    model.can_customer_cancel = ActiveValue::Set(1);
    // It may be another Shiprocket order. Cancelling looks up which one.
    model.shiprocket_external_order_id = ActiveValue::Set(None);
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE Orders SET fulfillment_status = 'booked', updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
        [order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

pub async fn update_shipment(
    txn: &DatabaseTransaction,
    request: Request<UpdateShipmentRequest>,
) -> Result<Response<ShipmentsResponse>, TonicStatus> {
    let req = request.into_inner();

    let existing = shipments::Entity::find_by_id(req.shipment_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found(format!("Shipment {} not found", req.shipment_id)))?;

    let order_id = existing.order_id;
    let current_awb = existing.awb_code.clone().unwrap_or_default();
    let awb = req.awb_code.map(|awb| awb.trim().to_string());
    let mut model = existing.into_active_model();
    if awb
        .as_deref()
        .is_some_and(|new| !new.is_empty() && !current_awb.is_empty() && new != current_awb)
    {
        start_new_parcel(txn, order_id, &mut model).await?;
    }

    if let Some(v) = req.shiprocket_order_id {
        model.shiprocket_order_id = ActiveValue::Set(Some(v));
    }
    if let Some(v) = awb {
        model.awb_code = ActiveValue::Set(Some(v));
    }
    if let Some(v) = req.carrier {
        model.carrier = ActiveValue::Set(Some(v));
    }

    if let Some(id) = req.shiprocket_status_id {
        model.shiprocket_status_id = ActiveValue::Set(Some(id));
        let lbl = req
            .shiprocket_status_label
            .clone()
            .unwrap_or_else(|| shiprocket_status_label_for_id(id));
        model.shiprocket_status_label = ActiveValue::Set(Some(lbl));
        if let Some(next) = map_shiprocket_id_to_shipment_status(id) {
            if matches!(
                next,
                ShipmentStatus::Delivered | ShipmentStatus::RtoDelivered
            ) {
                model.delivered_at = ActiveValue::Set(Some(Utc::now()));
            }
            model.shipment_status = ActiveValue::Set(next);
        }
    } else if let Some(lbl) = req.shiprocket_status_label {
        model.shiprocket_status_label = ActiveValue::Set(Some(lbl));
    }

    if let Some(status_str) = req.status {
        if let Some(st) = parse_shipment_status_str(&status_str) {
            if matches!(st, ShipmentStatus::Delivered | ShipmentStatus::RtoDelivered) {
                model.delivered_at = ActiveValue::Set(Some(Utc::now()));
            }
            model.shipment_status = ActiveValue::Set(st);
        }
    }

    if let Some(raw) = req.tracking_events_json {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            model.tracking_events = ActiveValue::Set(None);
        } else {
            let v: serde_json::Value = serde_json::from_str(trimmed).map_err(|_| {
                TonicStatus::invalid_argument("Invalid tracking_events JSON (must be a JSON array)")
            })?;
            if !v.is_array() {
                return Err(TonicStatus::invalid_argument(
                    "tracking_events JSON must be a JSON array",
                ));
            }
            model.tracking_events = ActiveValue::Set(Some(v));
        }
    }

    match model.update(txn).await {
        Ok(updated) => Ok(Response::new(ShipmentsResponse {
            items: vec![model_to_response(updated)],
        })),
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
