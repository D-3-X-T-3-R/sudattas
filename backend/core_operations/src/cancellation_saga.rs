//! Unified order settlement and inventory restore saga.
//!
//! Shared by customer cancel, partial item cancel, Shiprocket cancel/RTO webhooks, and retry jobs.

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::order_events::create_order_event;
use crate::handlers::payment_intents::review_evidence::{captured_payments, refund_by_hand_reason};
use crate::handlers::refunds::create_refund;
use crate::handlers::shipments::logistics_workflow::{
    alert_shipment_problem, count_events, record_event,
};

use crate::money::paise_to_decimal;
use crate::razorpay;
use chrono::{DateTime, Duration, Utc};
use core_db_entities::entity::sea_orm_active_enums::{PaymentStatus, Status as DbStatus};
use core_db_entities::entity::{
    exchange_requests, order_details, order_inventory_restore_items, orders, payment_intents,
    refund_attempts, refunds,
};
use proto::proto::core::{CreateOrderEventRequest, CreateRefundRequest};
use sea_orm::{
    sea_query::LockType, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
    DbBackend, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Statement,
    TransactionTrait,
};
use std::collections::HashSet;
use tonic::{Request, Status as TonicStatus};
use tracing::{info, warn};

fn line_total_minor_from_detail(detail: &order_details::Model) -> i64 {
    if detail.line_total_minor > 0 {
        return detail.line_total_minor;
    }
    if detail.line_total_minor == 0 && detail.discount_minor.is_some() {
        // New pricing snapshots persist discount metadata explicitly; 0 is a valid frozen line total.
        return 0;
    }
    i64::from(detail.unit_price_minor).saturating_mul(detail.quantity.max(0))
}

fn compute_target_refund_minor(details: &[order_details::Model], grand_total_minor: i64) -> i64 {
    let cancelled_line_minor: i64 = details
        .iter()
        .filter(|d| d.item_status.eq_ignore_ascii_case("cancelled"))
        .map(line_total_minor_from_detail)
        .sum();
    let all_items_cancelled = details
        .iter()
        .all(|d| d.item_status.eq_ignore_ascii_case("cancelled"));
    if all_items_cancelled {
        grand_total_minor.max(0)
    } else {
        cancelled_line_minor.max(0).min(grand_total_minor.max(0))
    }
}

fn all_items_cancelled(details: &[order_details::Model]) -> bool {
    details
        .iter()
        .all(|d| d.item_status.eq_ignore_ascii_case("cancelled"))
}

fn active_items_total_minor(details: &[order_details::Model]) -> i64 {
    details
        .iter()
        .filter(|d| !d.item_status.eq_ignore_ascii_case("cancelled"))
        .map(line_total_minor_from_detail)
        .sum::<i64>()
        .max(0)
}

fn remaining_after_processed_refunds(target_refund_minor: i64, settled_processed: i64) -> i64 {
    target_refund_minor.saturating_sub(settled_processed).max(0)
}

fn refund_attempt_is_stale_submitting(
    status: &str,
    updated_at: DateTime<Utc>,
    stale_before: DateTime<Utc>,
) -> bool {
    status.eq_ignore_ascii_case("submitting") && updated_at < stale_before
}

fn refund_attempt_is_claimable(
    status: &str,
    updated_at: DateTime<Utc>,
    stale_before: DateTime<Utc>,
) -> bool {
    status.eq_ignore_ascii_case("pending_external")
        || status.eq_ignore_ascii_case("submitted")
        || refund_attempt_is_stale_submitting(status, updated_at, stale_before)
}

#[cfg(test)]
fn should_call_gateway_refund(gateway_refund_id: Option<&str>) -> bool {
    gateway_refund_id
        .map(|id| id.trim().is_empty())
        .unwrap_or(true)
}

async fn set_order_refund_settlement_status(
    txn: &DatabaseTransaction,
    order_id: i64,
    status: &str,
) -> Result<(), TonicStatus> {
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE Orders SET refund_settlement_status = ?, updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
        [status.into(), order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn ensure_single_inventory_row_for_variant(
    txn: &DatabaseTransaction,
    variant_id: i64,
) -> Result<(), TonicStatus> {
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "SELECT COUNT(*) AS row_count FROM Inventory WHERE VariantID = ? FOR UPDATE",
            [variant_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::internal("Inventory row-count query returned no row"))?;
    let row_count = row
        .try_get::<i64>("", "row_count")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;

    match row_count {
        1 => Ok(()),
        0 => Err(TonicStatus::failed_precondition(format!(
            "No inventory row exists for variant {}",
            variant_id
        ))),
        _ => Err(TonicStatus::internal(format!(
            "Inventory data corruption: expected exactly 1 row for variant {}, found {}",
            variant_id, row_count
        ))),
    }
}

async fn insert_refund_attempt_no_intent(
    txn: &DatabaseTransaction,
    order_id: i64,
    amount_requested_paise: i64,
    status: &str,
    provider_error: &str,
    idempotency_key: &str,
) -> Result<(), TonicStatus> {
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"INSERT INTO RefundAttempts (
            order_id, payment_intent_id, razorpay_payment_id,
            amount_requested_paise, amount_sent_to_gateway_paise,
            gateway_refund_id, status, provider_error, idempotency_key
        ) VALUES (?, NULL, NULL, ?, 0, NULL, ?, ?, ?)"#,
        [
            order_id.into(),
            amount_requested_paise.into(),
            status.into(),
            provider_error.into(),
            idempotency_key.into(),
        ],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn insert_refund_attempt_pending_external(
    txn: &DatabaseTransaction,
    order_id: i64,
    payment_intent_id: i64,
    razorpay_payment_id: &str,
    amount_requested_paise: i64,
    amount_sent_to_gateway_paise: i64,
    idempotency_key: &str,
) -> Result<i64, TonicStatus> {
    let ins = txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"INSERT INTO RefundAttempts (
            order_id, payment_intent_id, razorpay_payment_id,
            amount_requested_paise, amount_sent_to_gateway_paise,
            gateway_refund_id, status, provider_error, idempotency_key
        ) VALUES (?,?,?,?,?, NULL, 'pending_external', NULL, ?)"#,
            [
                order_id.into(),
                payment_intent_id.into(),
                razorpay_payment_id.into(),
                amount_requested_paise.into(),
                amount_sent_to_gateway_paise.into(),
                idempotency_key.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    Ok(ins.last_insert_id() as i64)
}

async fn mark_refund_attempt_submitted_with_gateway(
    txn: &DatabaseTransaction,
    attempt_id: i64,
    gateway_refund_id: &str,
    provider_error: Option<&str>,
) -> Result<(), TonicStatus> {
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE RefundAttempts
           SET status = 'submitted',
               gateway_refund_id = ?,
               provider_error = ?,
               updated_at = UTC_TIMESTAMP()
           WHERE attempt_id = ?"#,
        [
            gateway_refund_id.into(),
            provider_error.into(),
            attempt_id.into(),
        ],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn mark_refund_attempt_failed(
    txn: &DatabaseTransaction,
    attempt_id: i64,
    provider_error: &str,
) -> Result<(), TonicStatus> {
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE RefundAttempts
           SET status = 'failed',
               provider_error = ?,
               updated_at = UTC_TIMESTAMP()
           WHERE attempt_id = ?"#,
        [provider_error.into(), attempt_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn has_open_refund_attempt(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<bool, TonicStatus> {
    let rows = refund_attempts::Entity::find()
        .filter(refund_attempts::Column::OrderId.eq(order_id))
        .filter(refund_attempts::Column::Status.is_in([
            "pending_external",
            "submitting",
            "submitted",
            // Still owed: an admin will retry or settle it. A second attempt would pay it twice.
            "needs_review",
        ]))
        .order_by_desc(refund_attempts::Column::AttemptId)
        .lock(LockType::Update)
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(!rows.is_empty())
}

async fn has_attempt_for_idempotency_key(
    txn: &DatabaseTransaction,
    order_id: i64,
    idempotency_key: &str,
) -> Result<bool, TonicStatus> {
    let row = refund_attempts::Entity::find()
        .filter(refund_attempts::Column::OrderId.eq(order_id))
        .filter(refund_attempts::Column::IdempotencyKey.eq(idempotency_key))
        .order_by_desc(refund_attempts::Column::AttemptId)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(row.is_some())
}

async fn mark_all_items_cancelled_for_full_order_if_needed(
    txn: &DatabaseTransaction,
    order: &orders::Model,
) -> Result<(), TonicStatus> {
    let cancelled_status_id = crate::order_state_machine::get_status_id(txn, "cancelled")
        .await?
        .ok_or_else(|| TonicStatus::internal("OrderStatus 'cancelled' not found"))?;

    if order.status_id != cancelled_status_id {
        return Ok(());
    }

    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE OrderDetails
           SET item_status = 'cancelled',
               cancelled_at = COALESCE(cancelled_at, UTC_TIMESTAMP())
           WHERE OrderID = ?
             AND item_status <> 'cancelled'"#,
        [order.order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn restore_inventory_for_cancelled_items_impl(
    txn: &DatabaseTransaction,
    order_id: i64,
    only_order_detail_ids: Option<&HashSet<i64>>,
) -> Result<(), TonicStatus> {
    let mut query = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order_id))
        .filter(order_details::Column::ItemStatus.eq("cancelled"));
    if let Some(ids) = only_order_detail_ids {
        query = query.filter(order_details::Column::OrderDetailId.is_in(ids.iter().copied()));
    }

    // Lock Inventory rows in sorted VariantID order (not DB return order, which is
    // unspecified without an ORDER BY) so two concurrent cancellations/restores whose
    // affected order details share overlapping variants always acquire the FOR UPDATE
    // locks in the same order, avoiding an InnoDB deadlock (error 1213) between them.
    let mut details = query.all(txn).await.map_err(map_db_error_to_status)?;
    details.sort_by_key(|d| d.variant_id);
    for d in &details {
        let ins = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"INSERT IGNORE INTO OrderInventoryRestoreItems (order_id, order_detail_id, restored_quantity)
                   VALUES (?, ?, ?)"#,
                [order_id.into(), d.order_detail_id.into(), d.quantity.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if ins.rows_affected() == 0 {
            continue;
        }
        ensure_single_inventory_row_for_variant(txn, d.variant_id).await?;
        let restore = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Inventory
                   SET QuantityAvailable = QuantityAvailable + ?
                   WHERE VariantID = ?"#,
                [d.quantity.into(), d.variant_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if restore.rows_affected() == 0 {
            return Err(TonicStatus::failed_precondition(format!(
                "No inventory row exists for variant {} while restoring cancelled order detail {}",
                d.variant_id, d.order_detail_id
            )));
        }
        if restore.rows_affected() > 1 {
            return Err(TonicStatus::internal(format!(
                "Inventory data corruption: restore update touched {} rows for variant {}",
                restore.rows_affected(),
                d.variant_id
            )));
        }
    }
    Ok(())
}

pub async fn restore_inventory_for_items(
    txn: &DatabaseTransaction,
    order_id: i64,
    order_detail_ids: &HashSet<i64>,
) -> Result<(), TonicStatus> {
    restore_inventory_for_cancelled_items_impl(txn, order_id, Some(order_detail_ids)).await
}

/// Backwards compatible helper used by old call sites.
pub async fn restore_inventory_once(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    restore_inventory_for_cancelled_items_impl(txn, order_id, None).await
}

/// The payment to return: one that was accepted, or one in review that Razorpay really captured.
async fn payment_to_refund(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<Option<payment_intents::Model>, TonicStatus> {
    Ok(payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order_id))
        .filter(payment_intents::Column::Status.is_in([DbStatus::Processed, DbStatus::NeedsReview]))
        .filter(payment_intents::Column::RazorpayPaymentId.is_not_null())
        .order_by_desc(payment_intents::Column::IntentId)
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?
        .into_iter()
        .find(|intent| {
            intent.status == DbStatus::Processed || !captured_payments(intent).is_empty()
        }))
}

/// An order sent to review is no longer marked `captured`, but its payment shows whether money
/// was taken and must be returned.
async fn payment_was_taken(
    txn: &DatabaseTransaction,
    order: &orders::Model,
) -> Result<bool, TonicStatus> {
    match order.payment_status {
        Some(PaymentStatus::Captured) => Ok(true),
        Some(PaymentStatus::NeedsReview) => {
            Ok(payment_to_refund(txn, order.order_id).await?.is_some())
        }
        _ => Ok(false),
    }
}

/// Once per order. An exchange replacement costs nothing, so there is no refund when it is
/// cancelled or comes back, and the customer is left with neither the item nor the money.
async fn tell_admin_if_replacement_ended(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    const TOLD: &str = "exchange_replacement_ended";
    let Some(exchange) = exchange_requests::Entity::find()
        .filter(exchange_requests::Column::ReplacementOrderId.eq(order_id))
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
    else {
        return Ok(());
    };
    if count_events(txn, order_id, TOLD).await? > 0 {
        return Ok(());
    }
    let advice = format!(
        "This order was the free replacement for exchange {} (original order {}). It was cancelled \
         or came back, and no money was refunded. The customer has neither the item nor the money. \
         Contact them, then send another replacement or refund the original order.",
        exchange.exchange_id, exchange.order_id
    );
    record_event(txn, order_id, TOLD, &advice).await?;
    alert_shipment_problem(
        txn,
        order_id,
        "Exchange replacement not delivered",
        "",
        &advice,
    )
    .await
}

/// Unified settlement path for full and partial cancellations.
pub async fn run_order_settlement(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    info!(order_id, "refund execution started");
    let order = orders::Entity::find_by_id(order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("order not found"))?;

    mark_all_items_cancelled_for_full_order_if_needed(txn, &order).await?;
    restore_inventory_for_cancelled_items_impl(txn, order_id, None).await?;

    let details = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order_id))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    if details.is_empty() {
        set_order_refund_settlement_status(txn, order_id, "refund_not_applicable").await?;
        return Ok(());
    }

    if all_items_cancelled(&details) {
        tell_admin_if_replacement_ended(txn, order_id).await?;
    }

    let target_refund_minor = compute_target_refund_minor(&details, order.grand_total_minor);

    let payment_method = order
        .payment_method
        .as_deref()
        .unwrap_or("prepaid")
        .trim()
        .to_lowercase();
    if payment_method == "cod" {
        let all_cancelled = all_items_cancelled(&details);
        let active_minor = active_items_total_minor(&details);
        let preserved_shipping_minor = order
            .shipping_charge_minor
            .or(order.shipping_minor)
            .unwrap_or(0)
            .max(0);
        let cod_payable_minor = if all_cancelled {
            0
        } else {
            active_minor.saturating_add(preserved_shipping_minor)
        };

        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Orders
               SET items_total_minor_after_discount = ?,
                   grand_total_minor = ?,
                   TotalAmount = ?,
                   updated_at = UTC_TIMESTAMP()
               WHERE OrderID = ?"#,
            [
                active_minor.into(),
                cod_payable_minor.into(),
                paise_to_decimal(cod_payable_minor).into(),
                order_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;

        set_order_refund_settlement_status(txn, order_id, "refund_not_applicable").await?;
        let _ = create_order_event(
            txn,
            Request::new(CreateOrderEventRequest {
                order_id,
                event_type: "cod_payable_updated".to_string(),
                from_status: None,
                to_status: None,
                actor_type: "system".to_string(),
                message: Some(if all_cancelled {
                    "COD order fully cancelled; payable reduced to 0".to_string()
                } else {
                    format!(
                        "COD order partially cancelled; payable updated to {} paise",
                        cod_payable_minor
                    )
                }),
            }),
        )
        .await;
        return Ok(());
    }

    let settled_processed = processed_refund_total(txn, order_id).await?;

    if target_refund_minor <= 0 {
        set_order_refund_settlement_status(txn, order_id, "refund_not_applicable").await?;
        return Ok(());
    }

    if settled_processed >= target_refund_minor {
        info!(order_id, "refund skipped - already processed");
        set_order_refund_settlement_status(txn, order_id, "refund_processed").await?;
        return Ok(());
    }

    if order
        .refund_settlement_status
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("refund_processed"))
        && settled_processed >= target_refund_minor
    {
        info!(order_id, "refund skipped - already processed");
        set_order_refund_settlement_status(txn, order_id, "refund_processed").await?;
        return Ok(());
    }

    if order
        .refund_settlement_status
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("refund_pending"))
    {
        info!(order_id, "refund skipped - already pending");
        return Ok(());
    }

    if has_open_refund_attempt(txn, order_id).await? {
        info!(order_id, "refund skipped - already pending");
        return Ok(());
    }

    if !payment_was_taken(txn, &order).await? {
        set_order_refund_settlement_status(txn, order_id, "refund_not_applicable").await?;
        return Ok(());
    }

    // An admin-placed order (place_order_admin) never creates a PaymentIntent — there is no live
    // Razorpay step for either of its payment methods. Real checkout orders always create exactly
    // one PaymentIntent, even before capture. So "zero PaymentIntent rows for this order, ever" is
    // a reliable signal this money was never in the payment gateway to begin with: it was
    // collected outside the system (cash/UPI/bank transfer), and cancelling it is the admin's
    // assertion that they've already returned it the same way. Record it as a completed refund
    // immediately (reusing create_refund's own ledger/over-refund-guard/Refunded-transition logic)
    // rather than queuing a gateway refund attempt that could never succeed.
    let has_any_intent = payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order_id))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)?
        > 0;
    if !has_any_intent {
        let remaining = remaining_after_processed_refunds(target_refund_minor, settled_processed);
        if remaining <= 0 {
            set_order_refund_settlement_status(txn, order_id, "refund_processed").await?;
            return Ok(());
        }
        create_refund(
            txn,
            Request::new(CreateRefundRequest {
                order_id,
                gateway_refund_id: format!("admin_settled_{order_id}_{remaining}"),
                amount_paise: remaining,
                currency: order.currency.clone(),
                line_items_refunded_json: None,
            }),
        )
        .await?;
        set_order_refund_settlement_status(txn, order_id, "refund_processed").await?;
        let _ = create_order_event(
            txn,
            Request::new(CreateOrderEventRequest {
                order_id,
                event_type: "refund_recorded_admin_settled".to_string(),
                from_status: None,
                to_status: None,
                actor_type: "system".to_string(),
                message: Some(format!(
                    "No online payment on file for this order; {} paise treated as already refunded by the admin outside the payment gateway",
                    remaining
                )),
            }),
        )
        .await;
        return Ok(());
    }

    let intent = match payment_to_refund(txn, order_id).await? {
        Some(i) => i,
        None => {
            set_order_refund_settlement_status(txn, order_id, "refund_failed").await?;
            insert_refund_attempt_no_intent(
                txn,
                order_id,
                target_refund_minor,
                "failed",
                "No canonical processed payment intent with razorpay_payment_id",
                &format!("no_intent:{order_id}"),
            )
            .await?;
            let _ = create_order_event(
                txn,
                Request::new(CreateOrderEventRequest {
                    order_id,
                    event_type: "refund_failed".to_string(),
                    from_status: None,
                    to_status: None,
                    actor_type: "system".to_string(),
                    message: Some(
                        "Refund could not start: no canonical captured payment intent".to_string(),
                    ),
                }),
            )
            .await;
            return Ok(());
        }
    };

    let payment_id = intent
        .razorpay_payment_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| TonicStatus::internal("payment id missing on intent"))?;

    let remaining = remaining_after_processed_refunds(target_refund_minor, settled_processed);
    let intent_cap = intent.amount_paise as i64;
    let send_amount = remaining.min(intent_cap).max(0);

    if send_amount <= 0 {
        set_order_refund_settlement_status(txn, order_id, "refund_not_applicable").await?;
        return Ok(());
    }

    let idem = format!("refund_{order_id}_{payment_id}_{target_refund_minor}");
    if has_attempt_for_idempotency_key(txn, order_id, &idem).await? {
        info!(order_id, idempotency_key = %idem, "refund skipped - attempt already exists");
        set_order_refund_settlement_status(txn, order_id, "refund_pending").await?;
        return Ok(());
    }
    set_order_refund_settlement_status(txn, order_id, "refund_pending").await?;
    let attempt_id = insert_refund_attempt_pending_external(
        txn,
        order_id,
        intent.intent_id,
        payment_id,
        remaining,
        send_amount,
        &idem,
    )
    .await?;
    if let Some(reason) = refund_by_hand_reason(&order, &intent) {
        // We cannot know what to send, so the refund starts out waiting for an admin.
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "UPDATE RefundAttempts SET status='needs_review',provider_error=? WHERE attempt_id=?",
            [reason.clone().into(), attempt_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
        create_order_event(
            txn,
            Request::new(CreateOrderEventRequest {
                order_id,
                event_type: "refund_needs_admin".to_string(),
                from_status: None,
                to_status: None,
                actor_type: "system".to_string(),
                message: Some(reason),
            }),
        )
        .await?;
        return Ok(());
    }
    if intent.status != DbStatus::Processed {
        // The refund is only accepted for a payment that is no longer in question.
        crate::handlers::payment_intents::capture_evidence::mark_intent_paid(
            txn,
            intent.clone(),
            payment_id,
        )
        .await?;
    }
    info!(
        order_id,
        payment_id,
        idempotency_key = %idem,
        attempt_id,
        "refund attempt persisted for post-commit worker processing"
    );
    info!(
        order_id,
        idempotency_key = %idem,
        "refund request deduped via idempotency key"
    );
    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id,
            event_type: "refund_pending_external".to_string(),
            from_status: None,
            to_status: None,
            actor_type: "system".to_string(),
            message: Some(format!(
                "Refund attempt queued for {} paise and will be processed post-commit",
                send_amount
            )),
        }),
    )
    .await;
    Ok(())
}

/// Money still owed for cancelled items.
pub async fn refund_still_owed(
    txn: &DatabaseTransaction,
    order: &orders::Model,
) -> Result<i64, TonicStatus> {
    let details = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order.order_id))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(remaining_after_processed_refunds(
        compute_target_refund_minor(&details, order.grand_total_minor),
        processed_refund_total(txn, order.order_id).await?,
    ))
}

pub async fn processed_refund_total(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<i64, TonicStatus> {
    Ok(refunds::Entity::find()
        .filter(refunds::Column::OrderId.eq(order_id))
        .filter(refunds::Column::Status.eq(DbStatus::Processed))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?
        .iter()
        .map(|r| r.amount_paise as i64)
        .sum())
}

/// Called when a refund completes. Settlement keeps one refund open at a time, so anything
/// cancelled in the meantime is still owed: queue it now. Does nothing while another refund is
/// open, or when the completed ones already cover every cancelled item (including refunds for
/// returned items, which are not cancelled).
pub async fn settle_remaining_refund(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    let order = orders::Entity::find_by_id(order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("order not found"))?;
    if order.refund_settlement_status.as_deref() != Some("refund_processed") {
        return Ok(());
    }
    let details = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order_id))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;
    let target_refund_minor = compute_target_refund_minor(&details, order.grand_total_minor);
    if details.is_empty() || processed_refund_total(txn, order_id).await? >= target_refund_minor {
        return Ok(());
    }
    run_order_settlement(txn, order_id).await
}

/// A refund can stay pending at Razorpay for days, and the webhook normally reports the end of it.
/// So ask more rarely the older it gets, and wait longer after every failure in a row but the first, up to
/// every 6 hours.
const SUBMITTED_REFUND_CHECK_DUE: &str = "updated_at <= DATE_SUB(UTC_TIMESTAMP(), INTERVAL LEAST(21600, GREATEST(TIMESTAMPDIFF(SECOND, created_at, UTC_TIMESTAMP()) DIV 10, IF(attempt_count > 1, 30 << LEAST(attempt_count, 10), 0))) SECOND)";

async fn claim_refund_attempt_ids(
    txn: &DatabaseTransaction,
    batch_limit: u64,
) -> Result<Vec<i64>, TonicStatus> {
    let reclaim_timeout_minutes = crate::order_policy::refund_reclaim_timeout_minutes();
    let stale_before = Utc::now() - Duration::minutes(reclaim_timeout_minutes);
    let rows = txn
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            format!(
                r#"SELECT attempt_id
                     , status
                     , updated_at
               FROM RefundAttempts
               WHERE status = 'pending_external'
                  OR (status = 'submitted' AND {SUBMITTED_REFUND_CHECK_DUE})
                  OR (
                      status = 'submitting'
                      AND updated_at < DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE)
                  )
               ORDER BY updated_at ASC, attempt_id ASC
               LIMIT ?
               FOR UPDATE SKIP LOCKED"#
            ),
            [
                reclaim_timeout_minutes.into(),
                i64::try_from(batch_limit).unwrap_or(i64::MAX).into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let mut ids = Vec::with_capacity(rows.len());
    let mut stale_submitting_reclaimed = 0_u64;
    for row in rows {
        let attempt_id = row
            .try_get::<i64>("", "attempt_id")
            .map_err(|e| TonicStatus::internal(e.to_string()))?;
        let status = row
            .try_get::<String>("", "status")
            .map_err(|e| TonicStatus::internal(e.to_string()))?;
        let updated_at = row
            .try_get::<DateTime<Utc>>("", "updated_at")
            .map_err(|e| TonicStatus::internal(e.to_string()))?;
        let claimable = refund_attempt_is_claimable(&status, updated_at, stale_before);
        if !claimable {
            continue;
        }
        if refund_attempt_is_stale_submitting(&status, updated_at, stale_before) {
            stale_submitting_reclaimed += 1;
        }

        let claim = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE RefundAttempts
                   SET status = 'submitting',
                       attempt_count = attempt_count + 1,
                       provider_error = NULL,
                       updated_at = UTC_TIMESTAMP()
                   WHERE attempt_id = ?
                     AND (
                         status IN ('pending_external', 'submitted')
                         OR (
                             status = 'submitting'
                             AND updated_at < DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE)
                         )
                     )"#,
                [attempt_id.into(), reclaim_timeout_minutes.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if claim.rows_affected() > 0 {
            ids.push(attempt_id);
        }
    }
    if stale_submitting_reclaimed > 0 {
        warn!(
            stale_submitting_reclaimed,
            reclaim_timeout_minutes, "refund worker: reclaiming stale submitting attempts"
        );
    }
    Ok(ids)
}

async fn process_claimed_refund_attempt(
    db: &DatabaseConnection,
    attempt_id: i64,
) -> Result<bool, TonicStatus> {
    let discovered = refund_attempts::Entity::find_by_id(attempt_id)
        .one(db)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Refund attempt missing"))?;
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    // Same order -> intent/attempt lock ordering as authenticated webhook application.
    let order = orders::Entity::find_by_id(discovered.order_id)
        .lock(LockType::Update)
        .one(&txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Refund order missing"))?;
    let attempt = refund_attempts::Entity::find_by_id(attempt_id)
        .lock(LockType::Update)
        .one(&txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Refund attempt missing"))?;
    if attempt.status != "submitting" {
        txn.rollback().await.ok();
        return Ok(false);
    }
    let payment = attempt
        .razorpay_payment_id
        .clone()
        .ok_or_else(|| TonicStatus::failed_precondition("Refund payment missing"))?;
    let currency = order.currency.clone().unwrap_or_default();
    if order.payment_method.as_deref() == Some("cod") {
        mark_refund_attempt_failed(&txn, attempt_id, "COD cannot have provider refunds").await?;
        txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(false);
    }
    let known = attempt
        .gateway_refund_id
        .clone()
        .filter(|id| !id.is_empty());
    let mut sent_before = false;
    if known.is_none() {
        let claim = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "INSERT IGNORE INTO RefundSubmissionsV2(attempt_id,state) VALUES (?,'submitting')",
                [attempt_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        sent_before = claim.rows_affected() != 1;
    }
    txn.commit().await.map_err(map_db_error_to_status)?;
    // No transaction is held during provider I/O. Anything sent before is GET-only.
    let evidence = if let Some(ref id) = known {
        razorpay::fetch_refund(id)
            .await
            .map_err(razorpay::RefundError::Unknown)
    } else if sent_before {
        match razorpay::find_refund(&payment, &attempt.idempotency_key).await {
            Ok(Some(found)) => Ok(found),
            Ok(None) => Err(razorpay::RefundError::Unknown(
                "Razorpay does not list this refund".into(),
            )),
            Err(reason) => Err(razorpay::RefundError::Unknown(reason)),
        }
    } else {
        razorpay::create_refund(
            &payment,
            attempt.amount_sent_to_gateway_paise,
            &attempt.idempotency_key,
        )
        .await
        .map(|r| razorpay::RefundEvidence {
            id: r.refund_id,
            payment_id: payment.clone(),
            amount: attempt.amount_sent_to_gateway_paise,
            currency: currency.clone(),
            status: r.status.unwrap_or_else(|| "pending".into()),
        })
    };
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    orders::Entity::find_by_id(order.order_id)
        .lock(LockType::Update)
        .one(&txn)
        .await
        .map_err(map_db_error_to_status)?;
    let current = refund_attempts::Entity::find_by_id(attempt_id)
        .lock(LockType::Update)
        .one(&txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Refund attempt disappeared"))?;
    if current.attempt_count != attempt.attempt_count
        || current.updated_at != attempt.updated_at
        || current.status != "submitting"
    {
        txn.rollback().await.ok();
        return Ok(false); // expired/reclaimed claimant is fenced
    }
    let evidence = match evidence {
        Ok(e) => e,
        Err(razorpay::RefundError::Refused(reason)) => {
            // Nothing was refunded, so an admin's Retry may send it again with the same key.
            txn.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "DELETE FROM RefundSubmissionsV2 WHERE attempt_id=?",
                [attempt_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
            txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql,
                "UPDATE RefundAttempts SET status='needs_review',provider_error=?,updated_at=UTC_TIMESTAMP() WHERE attempt_id=?",
                [format!("Razorpay refused the refund: {reason}").into(),attempt_id.into()])).await.map_err(map_db_error_to_status)?;
            txn.commit().await.map_err(map_db_error_to_status)?;
            return Ok(false);
        }
        Err(razorpay::RefundError::Unknown(reason)) => {
            warn!(attempt_id, reason, "refund worker: outcome unknown");
            let next = if known.is_some()
                && current.attempt_count < crate::order_policy::refund_max_attempts() as i32
            {
                "submitted"
            } else {
                "needs_review"
            };
            txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql,
                "UPDATE RefundAttempts SET status=?,provider_error='Razorpay gave no clear answer, so this will not be sent again. Check the payment in the Razorpay dashboard: Retry looks the refund up; if it is not there, refund it by hand and use Mark settled',updated_at=UTC_TIMESTAMP() WHERE attempt_id=?",
                [next.into(),attempt_id.into()])).await.map_err(map_db_error_to_status)?;
            txn.commit().await.map_err(map_db_error_to_status)?;
            return Ok(false);
        }
    };
    if evidence.id.is_empty()
        || evidence.payment_id != payment
        || evidence.amount != attempt.amount_sent_to_gateway_paise
        || evidence.currency != currency
        || known.as_deref().is_some_and(|id| id != evidence.id)
    {
        txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql,
            "UPDATE RefundAttempts SET status='needs_review',provider_error='Provider refund association mismatch' WHERE attempt_id=?",[attempt_id.into()])).await.map_err(map_db_error_to_status)?;
        txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(false);
    }
    // Persist acceptance outside the business savepoint. Even a local accounting
    // failure must retain the provider ID and must never cause another POST.
    mark_refund_attempt_submitted_with_gateway(&txn, attempt_id, &evidence.id, None).await?;
    txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql,
        "UPDATE RefundSubmissionsV2 SET state='accepted',updated_at=UTC_TIMESTAMP(6) WHERE attempt_id=?",
        [attempt_id.into()])).await.map_err(map_db_error_to_status)?;
    let business = txn.begin().await.map_err(map_db_error_to_status)?;
    let result = crate::handlers::refunds::evidence::apply(
        &business,
        order.order_id,
        &payment,
        &evidence.id,
        evidence.amount,
        &evidence.currency,
        &evidence.status,
    )
    .await;
    let processed = match result {
        Ok(outcome) => {
            business.commit().await.map_err(map_db_error_to_status)?;
            // `attempt_count` counts failures in a row, and this check worked.
            txn.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "UPDATE RefundAttempts SET attempt_count = 0, updated_at = updated_at WHERE attempt_id = ?",
                [attempt_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
            outcome == crate::handlers::refunds::evidence::Outcome::Processed
        }
        Err(e) => {
            business.rollback().await.map_err(map_db_error_to_status)?;
            if current.attempt_count >= crate::order_policy::refund_max_attempts() as i32 {
                txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql,
                    "UPDATE RefundAttempts SET status='needs_review',provider_error='Local refund application exhausted retries' WHERE attempt_id=?",[attempt_id.into()])).await.map_err(map_db_error_to_status)?;
            }
            tracing::warn!(attempt_id,error=%e,"refund accepted; local application deferred");
            false
        }
    };
    txn.commit().await.map_err(map_db_error_to_status)?;
    Ok(processed)
}
pub async fn process_pending_refund_attempts(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<u64, TonicStatus> {
    let claim_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let attempt_ids = claim_refund_attempt_ids(&claim_txn, batch_limit).await?;
    claim_txn.commit().await.map_err(map_db_error_to_status)?;
    if attempt_ids.is_empty() {
        return Ok(0);
    }

    let mut processed = 0_u64;
    for attempt_id in attempt_ids {
        match process_claimed_refund_attempt(db, attempt_id).await {
            Ok(true) => processed += 1,
            Ok(false) => {}
            Err(err) => {
                warn!(
                    attempt_id,
                    error = %err,
                    "refund worker: attempt processing failed and will be retried"
                );
            }
        }
    }

    Ok(processed)
}

/// Backwards compatible alias.
pub async fn run_full_order_settlement(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    run_order_settlement(txn, order_id).await
}

/// Exposed for tests.
pub async fn restored_items_count_for_order(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<u64, TonicStatus> {
    order_inventory_restore_items::Entity::find()
        .filter(order_inventory_restore_items::Column::OrderId.eq(order_id))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)
}

#[cfg(test)]
mod tests {
    use super::{
        claim_refund_attempt_ids, compute_target_refund_minor, line_total_minor_from_detail,
        refund_attempt_is_claimable, refund_attempt_is_stale_submitting,
        remaining_after_processed_refunds, should_call_gateway_refund,
    };
    use chrono::{Duration, Utc};
    use core_db_entities::entity::{order_details, refund_attempts};
    use sea_orm::prelude::DateTimeUtc;
    use sea_orm::{DatabaseBackend, MockDatabase, MockExecResult, TransactionTrait};

    fn sample_detail(
        order_detail_id: i64,
        item_status: &str,
        line_total_minor: i64,
        unit_price_minor: i32,
        quantity: i64,
        discount_minor: Option<i32>,
    ) -> order_details::Model {
        order_details::Model {
            order_detail_id,
            order_id: 1,
            variant_id: 1,
            quantity,
            price: None,
            line_total_minor,
            unit_price_minor,
            discount_minor,
            tax_minor: None,
            sku: None,
            title: None,
            line_attrs: None,
            item_status: item_status.to_string(),
            cancelled_at: None::<DateTimeUtc>,
        }
    }

    fn sample_refund_attempt(
        attempt_id: i64,
        status: &str,
        updated_at: DateTimeUtc,
    ) -> refund_attempts::Model {
        refund_attempts::Model {
            attempt_id,
            order_id: 1,
            payment_intent_id: Some(1),
            razorpay_payment_id: Some("pay_test_1".to_string()),
            amount_requested_paise: 500,
            amount_sent_to_gateway_paise: 500,
            gateway_refund_id: None,
            status: status.to_string(),
            provider_error: None,
            idempotency_key: format!("idem_{attempt_id}"),
            created_at: updated_at,
            updated_at,
            attempt_count: 0,
        }
    }

    #[test]
    fn line_total_zero_with_discount_snapshot_is_treated_as_zero_not_legacy_fallback() {
        let detail = sample_detail(1, "cancelled", 0, 1200, 1, Some(1200));
        assert_eq!(line_total_minor_from_detail(&detail), 0);
    }

    #[test]
    fn partial_refund_uses_cancelled_line_totals_only() {
        let details = vec![
            sample_detail(1, "cancelled", 1800, 2000, 1, Some(200)),
            sample_detail(2, "active", 1500, 1500, 1, Some(0)),
        ];
        let target = compute_target_refund_minor(&details, 3600);
        assert_eq!(target, 1800);
    }

    #[test]
    fn full_refund_uses_frozen_grand_total_including_shipping() {
        let details = vec![
            sample_detail(1, "cancelled", 1800, 2000, 1, Some(200)),
            sample_detail(2, "cancelled", 1500, 1500, 1, Some(0)),
        ];
        let target = compute_target_refund_minor(&details, 3499);
        assert_eq!(target, 3499);
    }

    #[test]
    fn processed_refunds_are_subtracted_for_remaining_due() {
        assert_eq!(remaining_after_processed_refunds(4000, 1500), 2500);
        assert_eq!(remaining_after_processed_refunds(4000, 4000), 0);
        assert_eq!(remaining_after_processed_refunds(4000, 4500), 0);
    }

    #[test]
    fn stale_submitting_refund_attempt_is_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        let updated_at = now - Duration::minutes(20);
        assert!(refund_attempt_is_stale_submitting(
            "submitting",
            updated_at,
            stale_before
        ));
        assert!(refund_attempt_is_claimable(
            "submitting",
            updated_at,
            stale_before
        ));
    }

    #[test]
    fn fresh_submitting_refund_attempt_is_not_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        let updated_at = now - Duration::minutes(1);
        assert!(!refund_attempt_is_stale_submitting(
            "submitting",
            updated_at,
            stale_before
        ));
        assert!(!refund_attempt_is_claimable(
            "submitting",
            updated_at,
            stale_before
        ));
    }

    #[test]
    fn pending_external_refund_attempt_remains_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        assert!(refund_attempt_is_claimable(
            "pending_external",
            now,
            stale_before
        ));
    }

    #[test]
    fn existing_gateway_refund_id_skips_new_gateway_call() {
        assert!(!should_call_gateway_refund(Some("rfnd_123")));
        assert!(should_call_gateway_refund(Some(" ")));
        assert!(should_call_gateway_refund(None));
    }

    #[tokio::test]
    async fn claim_refund_attempt_ids_reclaims_stale_submitting() {
        let now = Utc::now();
        let stale_attempt = sample_refund_attempt(9, "submitting", now - Duration::minutes(40));
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![stale_attempt]])
            .append_exec_results(vec![MockExecResult {
                last_insert_id: 0,
                rows_affected: 1,
            }])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let ids = claim_refund_attempt_ids(&txn, 10)
            .await
            .expect("claim stale submitting");
        assert_eq!(ids, vec![9]);
    }

    #[tokio::test]
    async fn claim_refund_attempt_ids_does_not_reclaim_fresh_submitting() {
        let now = Utc::now();
        let fresh_attempt = sample_refund_attempt(10, "submitting", now - Duration::minutes(1));
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![fresh_attempt]])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let ids = claim_refund_attempt_ids(&txn, 10)
            .await
            .expect("claim fresh submitting");
        assert!(
            ids.is_empty(),
            "fresh submitting attempts must not be reclaimed early"
        );
    }

    #[tokio::test]
    async fn claim_refund_attempt_ids_still_claims_pending_external() {
        let now = Utc::now();
        let pending_attempt = sample_refund_attempt(11, "pending_external", now);
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![pending_attempt]])
            .append_exec_results(vec![MockExecResult {
                last_insert_id: 0,
                rows_affected: 1,
            }])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let ids = claim_refund_attempt_ids(&txn, 10)
            .await
            .expect("claim pending_external");
        assert_eq!(ids, vec![11]);
    }
}
