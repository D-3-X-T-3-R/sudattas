use crate::handlers::db_errors::map_db_error_to_status;
use crate::integrations::shiprocket_status::{
    customer_tracking_label, map_shiprocket_id_to_shipment_status, shiprocket_status_label_for_id,
};
use chrono::Utc;
use core_db_entities::entity::sea_orm_active_enums::ShipmentStatus;
use core_db_entities::entity::shipments;
use proto::proto::core::{CreateShipmentRequest, ShipmentResponse, ShipmentsResponse};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ConnectionTrait, DatabaseTransaction, DbBackend, Statement,
};
use tonic::{Request, Response, Status as TonicStatus};

fn derive_line_status(req: &CreateShipmentRequest) -> ShipmentStatus {
    if let Some(known) = req
        .shiprocket_status_id
        .and_then(map_shiprocket_id_to_shipment_status)
    {
        return known;
    }
    if req.awb_code.is_some() || req.shiprocket_order_id.is_some() {
        return ShipmentStatus::AwbAssigned;
    }
    ShipmentStatus::Pending
}

fn status_to_wire_str(status: &ShipmentStatus) -> &'static str {
    match status {
        ShipmentStatus::Pending => "pending",
        ShipmentStatus::AwbAssigned => "awb_assigned",
        ShipmentStatus::LabelGenerated => "label_generated",
        ShipmentStatus::ManifestGenerated => "manifest_generated",
        ShipmentStatus::PickupScheduled => "pickup_scheduled",
        ShipmentStatus::PickedUp => "picked_up",
        ShipmentStatus::InTransit => "in_transit",
        ShipmentStatus::OutForDelivery => "out_for_delivery",
        ShipmentStatus::Delivered => "delivered",
        ShipmentStatus::RtoInitiated => "rto_initiated",
        ShipmentStatus::RtoDelivered => "rto_delivered",
        ShipmentStatus::Cancelled => "cancelled",
        ShipmentStatus::Lost => "lost",
        ShipmentStatus::Delayed => "delayed",
        ShipmentStatus::Failed => "failed",
    }
}

pub async fn create_shipment(
    txn: &DatabaseTransaction,
    request: Request<CreateShipmentRequest>,
) -> Result<Response<ShipmentsResponse>, TonicStatus> {
    let req = request.into_inner();
    super::logistics_workflow::validate_order_can_be_booked(txn, req.order_id, Utc::now(), true)
        .await?;

    let line_status = derive_line_status(&req);
    let sr_id = req.shiprocket_status_id;
    let sr_label = req
        .shiprocket_status_label
        .clone()
        .or_else(|| sr_id.map(shiprocket_status_label_for_id));

    let shipment = shipments::ActiveModel {
        shipment_id: ActiveValue::NotSet,
        order_id: ActiveValue::Set(req.order_id),
        shiprocket_order_id: ActiveValue::Set(req.shiprocket_order_id),
        shiprocket_external_order_id: ActiveValue::Set(None),
        awb_code: ActiveValue::Set(req.awb_code),
        carrier: ActiveValue::Set(req.carrier),
        selected_courier_id: ActiveValue::Set(None),
        selected_courier_name: ActiveValue::Set(None),
        quoted_shipping_cost: ActiveValue::Set(None),
        quoted_shipping_quote_payload: ActiveValue::Set(None),
        shiprocket_status_id: ActiveValue::Set(sr_id),
        shiprocket_status_label: ActiveValue::Set(sr_label),
        shipment_status: ActiveValue::Set(line_status),
        tracking_events: ActiveValue::Set(None),
        created_at: ActiveValue::Set(Some(Utc::now())),
        delivered_at: ActiveValue::Set(None),
        pickup_scheduled_for: ActiveValue::Set(None),
        logistics_status: ActiveValue::Set(Some("booked".to_string())),
        can_customer_cancel: ActiveValue::Set(0),
        razorpay_refund_id: ActiveValue::Set(None),
        refund_status: ActiveValue::Set(None),
        refund_initiated_at: ActiveValue::Set(None),
    };

    match shipment.insert(txn).await {
        Ok(model) => {
            txn.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "UPDATE Orders SET fulfillment_status = 'booked', updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
                [req.order_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;

            Ok(Response::new(ShipmentsResponse {
                items: vec![model_to_response(model)],
            }))
        }
        Err(e) => Err(map_db_error_to_status(e)),
    }
}

pub fn model_to_response(model: shipments::Model) -> ShipmentResponse {
    let tracking_events_json = model
        .tracking_events
        .as_ref()
        .map(std::string::ToString::to_string);
    let status_str = status_to_wire_str(&model.shipment_status).to_string();
    let customer_tracking_status =
        customer_tracking_label(model.shiprocket_status_id, Some(&model.shipment_status));
    ShipmentResponse {
        shipment_id: model.shipment_id,
        order_id: model.order_id,
        shiprocket_order_id: model.shiprocket_order_id,
        awb_code: model.awb_code,
        carrier: model.carrier,
        status: status_str,
        created_at: model.created_at.map(|t| t.to_string()).unwrap_or_default(),
        delivered_at: model.delivered_at.map(|t| t.to_string()),
        tracking_events_json,
        shiprocket_status_id: model.shiprocket_status_id,
        shiprocket_status_label: model.shiprocket_status_label,
        customer_tracking_status,
    }
}
