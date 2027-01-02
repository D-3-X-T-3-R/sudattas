//! The admin status dropdown. It only changes the label, so every change that must also move
//! stock, coupons or money is refused here and has its own action.
use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::order_events::create_order_event;
use crate::handlers::orders::order_response;
use crate::order_state_machine;
use core_db_entities::entity::orders;
use core_db_entities::entity::sea_orm_active_enums::PaymentStatus;
use proto::proto::core::{CreateOrderEventRequest, OrdersResponse, UpdateOrderRequest};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait,
    IntoActiveModel, QuerySelect,
};
use tonic::{Request, Response, Status};

/// Why this status cannot simply be picked, if it cannot.
fn refusal(order: &orders::Model, from: &str, to: &str) -> Option<&'static str> {
    let is_cod = order
        .payment_method
        .as_deref()
        .is_some_and(|method| method.trim().eq_ignore_ascii_case("cod"));
    if from == "needs_review" && order.payment_status == Some(PaymentStatus::NeedsReview) {
        return Some(
            "The payment for this order is under review. Use the review buttons to resolve it",
        );
    }
    match to {
        "cancelled" | "partially_cancelled" | "cancel_pending_logistics" => {
            Some("Use Cancel order instead: it also returns the stock and refunds the customer")
        }
        "refunded" => Some(
            "An order becomes refunded when the money is returned. Cancel it to start the refund",
        ),
        "confirmed" | "processing" | "shipped" | "delivered"
            if !is_cod && order.payment_status != Some(PaymentStatus::Captured) =>
        {
            Some("This order is not paid yet. It is confirmed when the payment arrives")
        }
        _ => None,
    }
}

/// Changes only the status. The customer, address and total in the request are ignored.
pub async fn update_order(
    txn: &DatabaseTransaction,
    request: Request<UpdateOrderRequest>,
) -> Result<Response<OrdersResponse>, Status> {
    let req = request.into_inner();

    let existing = orders::Entity::find_by_id(req.order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order not found"))?;
    let from_id = existing.status_id;
    if from_id == req.status_id {
        return Ok(Response::new(OrdersResponse {
            items: vec![order_response::from_model(&existing)],
        }));
    }

    let illegal = || {
        Status::invalid_argument(format!(
            "Illegal order state transition from status_id {} to {}",
            from_id, req.status_id
        ))
    };
    let from_name = order_state_machine::get_status_name(txn, from_id)
        .await?
        .ok_or_else(illegal)?;
    let to_name = order_state_machine::get_status_name(txn, req.status_id)
        .await?
        .ok_or_else(illegal)?;
    if !order_state_machine::can_transition_by_names(&from_name, &to_name) {
        return Err(illegal());
    }
    if let Some(reason) = refusal(&existing, &from_name, &to_name) {
        return Err(Status::failed_precondition(reason));
    }

    let mut active = existing.into_active_model();
    active.status_id = ActiveValue::Set(req.status_id);
    let model = active.update(txn).await.map_err(map_db_error_to_status)?;

    create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id: model.order_id,
            event_type: "status_changed".to_string(),
            message: Some(format!(
                "Order {} status changed to {}",
                model.order_id, to_name
            )),
            from_status: Some(from_name),
            to_status: Some(to_name),
            actor_type: "admin".to_string(),
        }),
    )
    .await?;

    Ok(Response::new(OrdersResponse {
        items: vec![order_response::from_model(&model)],
    }))
}
