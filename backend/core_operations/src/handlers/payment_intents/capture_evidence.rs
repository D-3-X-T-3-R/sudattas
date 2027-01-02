//! The only prepaid paid-transition entry point. Call with authenticated provider
//! evidence (raw-body verified webhook or authenticated read-only provider GET).
use super::finalize_order_paid;
use super::review_evidence::{captured_payments, with_captured, CapturedPayment};
use crate::cancellation_saga::run_order_settlement;
use crate::handlers::db_errors::map_db_error_to_status as db_err;
use crate::order_state_machine::{can_transition_by_names, transition_order_status, OrderState};
use core_db_entities::entity::sea_orm_active_enums::{PaymentStatus, Status as IntentStatus};
use core_db_entities::entity::{orders, payment_intents};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait,
    DatabaseTransaction, DbBackend, EntityTrait, IntoActiveModel, QueryFilter, QuerySelect,
    Statement,
};
use tonic::Status;

pub(crate) async fn mark_intent_paid(
    txn: &DatabaseTransaction,
    intent: payment_intents::Model,
    payment: &str,
) -> Result<(), Status> {
    let mut active = intent.into_active_model();
    active.razorpay_payment_id = ActiveValue::Set(Some(payment.into()));
    active.status = ActiveValue::Set(IntentStatus::Processed);
    active.update(txn).await.map_err(db_err)?;
    Ok(())
}

/// Razorpay has this money, but it cannot simply pay for the order. Keep what is needed to return
/// it, and put the order where an admin can resolve it.
async fn send_to_review(
    txn: &DatabaseTransaction,
    order: &orders::Model,
    status: &str,
    intent: payment_intents::Model,
    captured: CapturedPayment,
) -> Result<(), Status> {
    let message =
        format!("Razorpay captured {captured}, which needs a check before the order can go on");
    let metadata = with_captured(&intent, captured.clone());
    // A payment the browser only claimed gives way to the one Razorpay really captured.
    let keep_id = intent.razorpay_payment_id.is_some()
        && (intent.status == IntentStatus::Processed || !captured_payments(&intent).is_empty());
    let mut active = intent.into_active_model();
    active.metadata = ActiveValue::Set(Some(metadata));
    active.status = ActiveValue::Set(IntentStatus::NeedsReview);
    if !keep_id {
        active.razorpay_payment_id = ActiveValue::Set(Some(captured.payment_id));
    }
    active.update(txn).await.map_err(db_err)?;

    // A shipment that is being cancelled must finish that first; its refund then waits for an admin.
    let to_review = status != "needs_review"
        && status != "cancel_pending_logistics"
        && can_transition_by_names(status, "needs_review");
    if to_review {
        return transition_order_status(
            txn,
            order.order_id,
            OrderState::NeedsReview,
            "capture_needs_reconciliation",
            "system",
            Some(&message),
            Some(PaymentStatus::NeedsReview),
        )
        .await;
    }
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE Orders SET payment_status='needs_review' WHERE OrderID=?",
        [order.order_id.into()],
    ))
    .await
    .map_err(db_err)?;
    crate::handlers::order_events::create_order_event(
        txn,
        tonic::Request::new(proto::proto::core::CreateOrderEventRequest {
            order_id: order.order_id,
            event_type: "capture_needs_reconciliation".into(),
            from_status: None,
            to_status: None,
            actor_type: "system".into(),
            message: Some(message),
        }),
    )
    .await?;
    if status == "cancelled" {
        return run_order_settlement(txn, order.order_id).await;
    }
    Ok(())
}

pub async fn apply_captured_evidence(
    txn: &DatabaseTransaction,
    gateway: &str,
    payment: &str,
    amount: i64,
    currency: &str,
) -> Result<(), Status> {
    if payment.is_empty() || gateway.is_empty() || amount <= 0 || currency.is_empty() {
        return Err(Status::invalid_argument("Incomplete capture evidence"));
    }
    // Discovery only; every decision below uses current reads under locks.
    let found = payment_intents::Entity::find()
        .filter(payment_intents::Column::RazorpayOrderId.eq(gateway))
        .one(txn)
        .await
        .map_err(db_err)?
        .ok_or_else(|| Status::not_found("Payment intent not found"))?;
    let order_id = found
        .order_id
        .ok_or_else(|| Status::failed_precondition("Payment has no internal order"))?;
    // All callback/capture/refund/expiry paths acquire order before intent.
    let order = orders::Entity::find_by_id(order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(db_err)?
        .ok_or_else(|| Status::not_found("Order not found"))?;
    let intent = payment_intents::Entity::find_by_id(found.intent_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(db_err)?
        .ok_or_else(|| Status::not_found("Intent not found"))?;
    let association_ok = intent.order_id == Some(order_id)
        && intent.user_id == Some(order.user_id)
        && intent.razorpay_order_id == gateway
        && intent.amount_paise as i64 == amount
        && order.grand_total_minor == amount
        && currency == "INR"
        && intent.currency.as_deref() == Some(currency)
        && order.currency.as_deref() == Some(currency)
        && intent
            .razorpay_payment_id
            .as_deref()
            .is_none_or(|id| id == payment);
    let status = crate::order_state_machine::get_status_name(txn, order.status_id)
        .await?
        .unwrap_or_default();
    // A duplicate capture after a refund/cancellation is historical evidence,
    // not a new late payment. Do not undo the refund or reopen fulfilment.
    if association_ok
        && intent.status == IntentStatus::Processed
        && intent.razorpay_payment_id.as_deref() == Some(payment)
        && (order.payment_status == Some(PaymentStatus::Captured)
            || matches!(status.as_str(), "refunded" | "cancelled"))
    {
        return Ok(());
    }
    // The payment is exactly what we asked for, but the order was cancelled or ran out before the
    // money arrived. The stock is already released, so keep the payment id and give it all back.
    let first_payment = association_ok
        && order.payment_method.as_deref() != Some("cod")
        && order.payment_status != Some(PaymentStatus::Captured);
    if first_payment && status == "cancelled" {
        mark_intent_paid(txn, intent, payment).await?;
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "UPDATE Orders SET payment_status='captured' WHERE OrderID=?",
            [order_id.into()],
        ))
        .await
        .map_err(db_err)?;
        crate::handlers::order_events::create_order_event(
            txn,
            tonic::Request::new(proto::proto::core::CreateOrderEventRequest {
                order_id,
                event_type: "late_payment_refund".into(),
                from_status: None,
                to_status: None,
                actor_type: "system".into(),
                message: Some("Paid after the order was cancelled; refunding in full".into()),
            }),
        )
        .await?;
        return run_order_settlement(txn, order_id).await;
    }
    // Some items were cancelled while the customer paid for all of them. The others are still
    // reserved: confirm those and return the money for the cancelled ones.
    if first_payment && status == "partially_cancelled" && intent.status != IntentStatus::Processed
    {
        mark_intent_paid(txn, intent, payment).await?;
        finalize_order_paid(
            txn,
            order_id,
            "payment_captured",
            "system",
            "Verified provider capture",
        )
        .await?;
        transition_order_status(
            txn,
            order_id,
            OrderState::PartiallyCancelled,
            "payment_captured",
            "system",
            Some("Some items were cancelled before the payment arrived"),
            None,
        )
        .await?;
        return run_order_settlement(txn, order_id).await;
    }
    let restored = txn.query_one_raw(Statement::from_sql_and_values(DbBackend::MySql,
        "SELECT order_id FROM OrderInventoryRestores WHERE order_id=? LIMIT 1 FOR UPDATE",
        [order_id.into()])).await.map_err(db_err)?.is_some()
        || txn.query_one_raw(Statement::from_sql_and_values(DbBackend::MySql,
        "SELECT order_id FROM OrderInventoryRestoreItems WHERE order_id=? LIMIT 1 FOR UPDATE",
        [order_id.into()])).await.map_err(db_err)?.is_some();
    // The intent's own status does not matter here: our payment check may have given up on a good
    // payment, or an earlier try failed. Only the order and its stock decide.
    if !association_ok
        || matches!(
            status.as_str(),
            "cancelled"
                | "refunded"
                | "needs_review"
                | "partially_cancelled"
                | "cancel_pending_logistics"
        )
        || restored
    {
        return send_to_review(
            txn,
            &order,
            &status,
            intent,
            CapturedPayment {
                payment_id: payment.into(),
                amount,
                currency: currency.into(),
            },
        )
        .await;
    }
    if order.payment_method.as_deref() == Some("cod") {
        return Err(Status::failed_precondition("Unexpected capture for COD"));
    }
    mark_intent_paid(txn, intent, payment).await?;
    // Captured legacy orders are adopted without a second ledger posting.
    finalize_order_paid(
        txn,
        order_id,
        "payment_captured",
        "system",
        "Verified provider capture",
    )
    .await?;
    Ok(())
}
