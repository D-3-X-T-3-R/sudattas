//! P1 Manual recovery for RefundAttempts stuck in `needs_review`: admin either retries the
//! gateway call (resets the attempt for the worker to pick up again) or marks it manually
//! settled (e.g. the refund was actually issued outside the system). Mirrors
//! core_operations::handlers::orders::resolve_needs_review's pattern for Orders.needs_review.

use super::create_refund;
use crate::cancellation_saga::{
    processed_refund_total, refund_still_owed, settle_remaining_refund,
};
use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::order_events::create_order_event;
use crate::handlers::returns::{find_return_by_refund_attempt, set_return_status_and_items};
use core_db_entities::entity::sea_orm_active_enums::Status as RefundStatus;
use core_db_entities::entity::{orders, refund_attempts, refunds};
use proto::proto::core::{
    CreateOrderEventRequest, CreateRefundRequest, ResolveRefundAttemptNeedsReviewRequest,
    ResolveRefundAttemptNeedsReviewResponse,
};
use sea_orm::{
    sea_query::LockType, ColumnTrait, ConnectionTrait, DatabaseTransaction, DbBackend, EntityTrait,
    QueryFilter, QuerySelect, Statement,
};
use tonic::{Request, Response, Status};

/// Razorpay accepted this refund and later reported that it failed. That refund is final, so
/// Retry needs a new one: forget the old id and use a new key, because the old key would only
/// return the failed refund again.
async fn start_over_if_refund_failed(
    txn: &DatabaseTransaction,
    attempt: &refund_attempts::Model,
) -> Result<(), Status> {
    let Some(old_id) = attempt.gateway_refund_id.as_deref() else {
        return Ok(());
    };
    let failed = refunds::Entity::find()
        .filter(refunds::Column::GatewayRefundId.eq(old_id))
        .filter(refunds::Column::Status.eq(RefundStatus::Failed))
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .is_some();
    if !failed {
        return Ok(());
    }
    for (sql, values) in [
        (
            "UPDATE RefundAttempts SET gateway_refund_id=NULL, idempotency_key=? WHERE attempt_id=?",
            vec![
                format!("retry_{}_{old_id}", attempt.attempt_id).into(),
                attempt.attempt_id.into(),
            ],
        ),
        (
            "DELETE FROM RefundSubmissionsV2 WHERE attempt_id=?",
            vec![attempt.attempt_id.into()],
        ),
        (
            "UPDATE Orders SET refund_settlement_status='refund_pending' WHERE OrderID=?",
            vec![attempt.order_id.into()],
        ),
    ] {
        txn.execute_raw(Statement::from_sql_and_values(DbBackend::MySql, sql, values))
            .await
            .map_err(map_db_error_to_status)?;
    }
    Ok(())
}

/// Where Razorpay stands with the refund it accepted for this attempt, if it accepted one.
async fn accepted_refund(
    txn: &DatabaseTransaction,
    attempt: &refund_attempts::Model,
) -> Result<Option<(String, RefundStatus)>, Status> {
    let Some(id) = attempt
        .gateway_refund_id
        .as_deref()
        .filter(|id| !id.trim().is_empty())
    else {
        return Ok(None);
    };
    let status = refunds::Entity::find()
        .filter(refunds::Column::GatewayRefundId.eq(id))
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .and_then(|refund| refund.status)
        .unwrap_or(RefundStatus::Pending);
    Ok(Some((id.to_string(), status)))
}

/// The admin says this money was returned. Record it like any other refund, then queue whatever is
/// still owed on the order.
async fn settle_manually(
    txn: &DatabaseTransaction,
    order: &orders::Model,
    attempt: &refund_attempts::Model,
) -> Result<(), Status> {
    let returned = find_return_by_refund_attempt(txn, attempt.attempt_id).await?;
    let owed = if returned.is_some() {
        order.grand_total_minor - processed_refund_total(txn, order.order_id).await?
    } else {
        refund_still_owed(txn, order).await?
    };
    let amount = if attempt.amount_sent_to_gateway_paise > 0 {
        attempt.amount_sent_to_gateway_paise
    } else {
        attempt.amount_requested_paise
    };
    // A refund that Razorpay accepted is the same money, so it is recorded under its own id and
    // counted once, even when Razorpay confirms it later. If it failed there, the admin paid the
    // customer another way.
    let (amount, refund_id) = match accepted_refund(txn, attempt).await? {
        Some((_, RefundStatus::Processed)) => (0, String::new()),
        Some((id, status)) if status != RefundStatus::Failed && owed >= amount => (amount, id),
        // Less, or nothing, if the admin already added this refund to the ledger by hand.
        _ => (amount.min(owed), format!("manual_{}", attempt.attempt_id)),
    };
    if amount > 0 {
        create_refund(
            txn,
            Request::new(CreateRefundRequest {
                order_id: order.order_id,
                gateway_refund_id: refund_id,
                amount_paise: amount,
                currency: order.currency.clone(),
                line_items_refunded_json: None,
            }),
        )
        .await?;
    }
    for sql in [
        "UPDATE RefundAttempts SET status='resolved', updated_at=UTC_TIMESTAMP() WHERE attempt_id=?",
        "UPDATE Orders SET refund_settlement_status=IF(EXISTS(SELECT 1 FROM RefundAttempts a WHERE a.order_id=OrderID AND a.status IN ('pending_external','submitting','submitted','needs_review')),'refund_pending','refund_processed') WHERE OrderID=(SELECT order_id FROM RefundAttempts WHERE attempt_id=?)",
    ] {
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            sql,
            [attempt.attempt_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    }
    if let Some(returned) = returned {
        set_return_status_and_items(txn, returned.return_id, "refunded").await?;
    }
    settle_remaining_refund(txn, order.order_id).await
}

pub async fn resolve_refund_attempt_needs_review(
    txn: &DatabaseTransaction,
    request: Request<ResolveRefundAttemptNeedsReviewRequest>,
) -> Result<Response<ResolveRefundAttemptNeedsReviewResponse>, Status> {
    let req = request.into_inner();

    let not_found = || Status::not_found(format!("RefundAttempt {} not found", req.attempt_id));
    let found = refund_attempts::Entity::find_by_id(req.attempt_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(not_found)?;
    // Order before attempt, like the refund worker. Without the locks, Retry and Mark settled
    // pressed together would both go through and pay twice.
    let order = orders::Entity::find_by_id(found.order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Refund order not found"))?;
    let attempt = refund_attempts::Entity::find_by_id(req.attempt_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(not_found)?;

    if attempt.status != "needs_review" {
        return Err(Status::failed_precondition(format!(
            "RefundAttempt is not in needs_review (current: {})",
            attempt.status
        )));
    }

    let resolution = req.resolution.trim().to_lowercase();
    let (new_status, message) = match resolution.as_str() {
        "retry" => (
            "pending_external",
            format!(
                "Refund attempt {} reset to pending_external for retry by admin {}",
                req.attempt_id, req.actor_id
            ),
        ),
        "mark_settled" => (
            "resolved",
            format!(
                "Refund attempt {} manually marked settled by admin {}",
                req.attempt_id, req.actor_id
            ),
        ),
        _ => {
            return Err(Status::invalid_argument(
                "resolution must be one of: retry, mark_settled",
            ));
        }
    };

    if resolution == "retry" {
        start_over_if_refund_failed(txn, &attempt).await?;
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE RefundAttempts
               SET status = ?,
                   attempt_count = 0,
                   provider_error = NULL,
                   updated_at = UTC_TIMESTAMP()
               WHERE attempt_id = ?"#,
            [new_status.into(), req.attempt_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    } else {
        settle_manually(txn, &order, &attempt).await?;
    }

    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id: attempt.order_id,
            event_type: "refund_attempt_needs_review_resolved".to_string(),
            from_status: None,
            to_status: None,
            actor_type: "admin".to_string(),
            message: Some(message.clone()),
        }),
    )
    .await;

    Ok(Response::new(ResolveRefundAttemptNeedsReviewResponse {
        success: true,
        message,
    }))
}
