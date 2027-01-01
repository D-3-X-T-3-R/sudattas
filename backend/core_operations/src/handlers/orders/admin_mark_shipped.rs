//! P1 Admin: mark order as shipped with enforced state machine; optional tracking.

use crate::handlers::shipments::logistics_workflow::lock_order_status;
use crate::handlers::shipments::{book_order_after_validation, create_shipment, update_shipment};
use crate::order_state_machine;
use core_db_entities::entity::shipments;
use proto::proto::core::{
    AdminMarkOrderShippedRequest, AdminMarkOrderShippedResponse, CreateShipmentRequest,
    UpdateShipmentRequest,
};
use sea_orm::{ColumnTrait, DatabaseConnection, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

/// Marking the order shipped tells the customer, so it waits until a courier has the booking. The
/// booking itself goes on in the background.
fn courier_not_booked_yet() -> Status {
    Status::failed_precondition(
        "The courier is being booked, so the order is not marked as shipped yet. It changes to \
         shipped by itself when the courier picks it up, or you can mark it once it has a tracking \
         number.",
    )
}

pub async fn admin_mark_order_shipped(
    txn: &DatabaseTransaction,
    db: &DatabaseConnection,
    request: Request<AdminMarkOrderShippedRequest>,
) -> Result<Response<AdminMarkOrderShippedResponse>, Status> {
    let req = request.into_inner();

    let existing = shipments::Entity::find()
        .filter(shipments::Column::OrderId.eq(req.order_id))
        .one(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    let has_tracking =
        req.awb_code.is_some() || req.carrier.is_some() || req.shiprocket_order_id.is_some();
    let shipment_id: i64 = if let Some(ship) = existing {
        let booking = ship
            .logistics_status
            .as_deref()
            .is_some_and(|s| s.starts_with("booking_"));
        if booking && !has_tracking {
            return Err(courier_not_booked_yet());
        }
        ship.shipment_id
    } else if req.shiprocket_book == Some(true) {
        // Commits on its own, so the booking stays requested although `txn` is rolled back.
        book_order_after_validation(
            db,
            req.order_id,
            chrono::Utc::now(),
            "shipment_booked_admin",
        )
        .await?;
        return Err(courier_not_booked_yet());
    } else if has_tracking {
        let created = create_shipment(
            txn,
            Request::new(CreateShipmentRequest {
                order_id: req.order_id,
                shiprocket_order_id: req.shiprocket_order_id.clone(),
                awb_code: req.awb_code.clone(),
                carrier: req.carrier.clone(),
                shiprocket_status_id: req.shiprocket_status_id,
                shiprocket_status_label: req.shiprocket_status_label.clone(),
            }),
        )
        .await?
        .into_inner()
        .items
        .into_iter()
        .next()
        .ok_or_else(|| Status::internal("create_shipment returned no shipment"))?;
        created.shipment_id
    } else {
        return Err(Status::failed_precondition(
            "Shipment is not booked yet. Use delayed booking flow or shiprocket_book=true after eligibility.",
        ));
    };
    // The order first, then the shipment: cancelling and courier updates lock them in that order.
    lock_order_status(txn, req.order_id).await?;
    if has_tracking {
        update_shipment(
            txn,
            Request::new(UpdateShipmentRequest {
                shipment_id,
                shiprocket_order_id: req.shiprocket_order_id.clone(),
                awb_code: req.awb_code,
                carrier: req.carrier,
                status: None,
                tracking_events_json: None,
                shiprocket_status_id: req.shiprocket_status_id,
                shiprocket_status_label: req.shiprocket_status_label.clone(),
            }),
        )
        .await?;
    }

    order_state_machine::transition_order_status(
        txn,
        req.order_id,
        order_state_machine::OrderState::Shipped,
        "admin_mark_shipped",
        "admin",
        None,
        None,
    )
    .await?;

    Ok(Response::new(AdminMarkOrderShippedResponse {
        order_id: req.order_id,
        shipment_id,
    }))
}
