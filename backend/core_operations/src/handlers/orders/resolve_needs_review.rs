//! P1 Manual NeedsReview resolution: admin marks order as paid / cancelled / refunded with audit.

use crate::cancellation_saga::run_order_settlement;
use crate::handlers::coupons::release_coupon_use;
use crate::order_state_machine;
use core_db_entities::entity::sea_orm_active_enums::PaymentStatus;
use core_db_entities::entity::{order_status, orders};
use proto::proto::core::{ResolveNeedsReviewRequest, ResolveNeedsReviewResponse};
use sea_orm::{sea_query::LockType, DatabaseTransaction, EntityTrait, QuerySelect};
use tonic::{Request, Response, Status};

pub async fn resolve_needs_review(
    txn: &DatabaseTransaction,
    request: Request<ResolveNeedsReviewRequest>,
) -> Result<Response<ResolveNeedsReviewResponse>, Status> {
    let req = request.into_inner();

    let order = orders::Entity::find_by_id(req.order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found(format!("Order {} not found", req.order_id)))?;

    let status_row = order_status::Entity::find_by_id(order.status_id)
        .one(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::internal("OrderStatus not found"))?;

    if status_row.status_name != "needs_review" {
        return Err(Status::failed_precondition(format!(
            "Order is not in needs_review (current: {})",
            status_row.status_name
        )));
    }

    let resolution = req.resolution.trim().to_lowercase();
    let (to_state, set_payment_status, message) = match resolution.as_str() {
        "paid" => (
            order_state_machine::OrderState::Paid,
            Some(PaymentStatus::Captured),
            format!("Order marked as paid by admin {}", req.actor_id),
        ),
        "cancelled" => (
            order_state_machine::OrderState::Cancelled,
            None,
            format!("Order cancelled by admin {}", req.actor_id),
        ),
        // Cancelled like any other order first: that queues the refund, and the order becomes
        // refunded when the money is actually returned.
        "refunded" => (
            order_state_machine::OrderState::Cancelled,
            None,
            format!("Order refund requested by admin {}", req.actor_id),
        ),
        _ => {
            return Err(Status::invalid_argument(
                "resolution must be one of: paid, cancelled, refunded",
            ));
        }
    };

    order_state_machine::transition_order_status(
        txn,
        req.order_id,
        to_state,
        "needs_review_resolved",
        "admin",
        Some(&message),
        set_payment_status,
    )
    .await?;

    let mut refund_queued = false;
    if to_state == order_state_machine::OrderState::Cancelled {
        // Before the stock, like every cancellation.
        release_coupon_use(txn, req.order_id).await?;
        run_order_settlement(txn, req.order_id).await?;
        let settled = orders::Entity::find_by_id(req.order_id)
            .one(txn)
            .await
            .map_err(|e| Status::internal(e.to_string()))?
            .ok_or_else(|| Status::not_found("Order not found"))?;
        refund_queued = settled.refund_settlement_status.as_deref() == Some("refund_pending");
        if resolution == "refunded"
            && settled.refund_settlement_status.as_deref() == Some("refund_not_applicable")
        {
            // No money was taken through Razorpay, so there is nothing to wait for.
            order_state_machine::transition_order_status(
                txn,
                req.order_id,
                order_state_machine::OrderState::Refunded,
                "needs_review_resolved",
                "admin",
                Some(&message),
                Some(PaymentStatus::Failed),
            )
            .await?;
        }
    }

    let short_message = match (resolution.as_str(), refund_queued) {
        ("paid", _) => "Order marked as paid",
        (_, true) => "Order cancelled; the refund is on its way",
        ("refunded", false) => "Order marked as refunded",
        _ => "Order cancelled",
    };

    Ok(Response::new(ResolveNeedsReviewResponse {
        success: true,
        message: short_message.to_string(),
    }))
}
