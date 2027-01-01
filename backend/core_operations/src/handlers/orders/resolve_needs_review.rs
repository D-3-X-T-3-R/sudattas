//! P1 Manual NeedsReview resolution: admin marks order as paid / cancelled / refunded with audit.

use crate::cancellation_saga::run_order_settlement;
use crate::handlers::coupons::release_coupon_use;
use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::payment_intents::capture_evidence::mark_intent_paid;
use crate::handlers::payment_intents::finalize_order_paid;
use crate::order_state_machine;
use core_db_entities::entity::sea_orm_active_enums::{PaymentStatus, Status as IntentStatus};
use core_db_entities::entity::{order_details, order_status, orders, payment_intents};
use proto::proto::core::{ResolveNeedsReviewRequest, ResolveNeedsReviewResponse};
use sea_orm::{
    sea_query::LockType, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter, QuerySelect,
};
use tonic::{Request, Response, Status};

/// A payment we know the id of, whose outcome is still open.
async fn open_payment(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<Option<(payment_intents::Model, String)>, Status> {
    let intent = payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order_id))
        .filter(
            payment_intents::Column::Status
                .is_in([IntentStatus::ClientVerified, IntentStatus::NeedsReview]),
        )
        .filter(payment_intents::Column::RazorpayPaymentId.is_not_null())
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(intent.and_then(|i| i.razorpay_payment_id.clone().map(|payment| (i, payment))))
}

/// Mark paid: the same steps as a confirmed payment, for the items that are still on the order.
async fn accept_payment(
    txn: &DatabaseTransaction,
    order: &orders::Model,
    message: &str,
) -> Result<(), Status> {
    let lines = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order.order_id))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    let cancelled = lines
        .iter()
        .filter(|line| line.item_status.eq_ignore_ascii_case("cancelled"))
        .count();
    if cancelled > 0 && cancelled == lines.len() {
        return Err(Status::failed_precondition(
            "Every item on this order was cancelled and its stock released. Refund it instead",
        ));
    }
    if let Some((intent, payment)) = open_payment(txn, order.order_id).await? {
        mark_intent_paid(txn, intent, &payment).await?;
        finalize_order_paid(
            txn,
            order.order_id,
            "needs_review_resolved",
            "admin",
            message,
        )
        .await?;
    }
    // Does nothing more if the payment above already confirmed the order.
    order_state_machine::transition_order_status(
        txn,
        order.order_id,
        order_state_machine::OrderState::Paid,
        "needs_review_resolved",
        "admin",
        Some(message),
        Some(PaymentStatus::Captured),
    )
    .await?;
    if cancelled > 0 {
        order_state_machine::transition_order_status(
            txn,
            order.order_id,
            order_state_machine::OrderState::PartiallyCancelled,
            "needs_review_resolved",
            "admin",
            Some("Some items were cancelled before the payment was accepted"),
            None,
        )
        .await?;
        run_order_settlement(txn, order.order_id).await?;
    }
    Ok(())
}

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
    let (to_state, message) = match resolution.as_str() {
        "paid" => (
            order_state_machine::OrderState::Paid,
            format!("Order marked as paid by admin {}", req.actor_id),
        ),
        "cancelled" => (
            order_state_machine::OrderState::Cancelled,
            format!("Order cancelled by admin {}", req.actor_id),
        ),
        // Cancelled like any other order first: that queues the refund, and the order becomes
        // refunded when the money is actually returned.
        "refunded" => (
            order_state_machine::OrderState::Cancelled,
            format!("Order refund requested by admin {}", req.actor_id),
        ),
        _ => {
            return Err(Status::invalid_argument(
                "resolution must be one of: paid, cancelled, refunded",
            ));
        }
    };

    if to_state == order_state_machine::OrderState::Paid {
        accept_payment(txn, &order, &message).await?;
        return Ok(Response::new(ResolveNeedsReviewResponse {
            success: true,
            message: "Order marked as paid".to_string(),
        }));
    }

    order_state_machine::transition_order_status(
        txn,
        req.order_id,
        to_state,
        "needs_review_resolved",
        "admin",
        Some(&message),
        None,
    )
    .await?;
    // Before the stock, like every cancellation.
    release_coupon_use(txn, req.order_id).await?;
    run_order_settlement(txn, req.order_id).await?;
    let settlement = orders::Entity::find_by_id(req.order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order not found"))?
        .refund_settlement_status;
    let short_message = match settlement.as_deref() {
        Some("refund_pending") => {
            "Order cancelled. The refund is waiting; follow it on the Refunds page"
        }
        Some("refund_failed") => {
            "Order cancelled, but no payment was found to refund. Check it in Razorpay"
        }
        Some("refund_not_applicable") if open_payment(txn, req.order_id).await?.is_some() => {
            "Order cancelled. Razorpay has not confirmed the payment; if it does, the money is \
             refunded automatically"
        }
        Some("refund_not_applicable") if resolution == "refunded" => {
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
            "Order marked as refunded"
        }
        _ => "Order cancelled",
    };

    Ok(Response::new(ResolveNeedsReviewResponse {
        success: true,
        message: short_message.to_string(),
    }))
}
