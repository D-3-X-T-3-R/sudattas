//! P1 Outbox worker: process pending outbox_events idempotently (deliver then mark processed).
//! A failed delivery stays Pending and is tried again at growing intervals, so that messages which
//! can never be delivered do not fill every batch. After a day of failures it is given up, and an
//! admin is told.
//!
//! `published_at` holds the time of the last try until the message is sent.

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::outbox::{
    enqueue_admin_notice, ADMIN_ORDER_EMAIL, ADMIN_ORDER_PUSH, INVOICE_REQUESTED,
};
use crate::notifications::delivery;
use chrono::{DateTime, Duration, Utc};
use core_db_entities::entity::outbox_events;
use core_db_entities::entity::sea_orm_active_enums::Status as OutboxStatus;
use sea_orm::{
    sea_query::Expr, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection,
    DatabaseTransaction, DbBackend, EntityTrait, QueryFilter, QueryOrder, QuerySelect, Statement,
    TransactionTrait,
};
use tonic::Status;
use tracing::{error, warn};

/// A message that still fails this long after it was queued is given up.
const GIVE_UP_AFTER_HOURS: i64 = 24;
/// Waits as long as the message has been failing already: 1 minute, then doubling up to 6 hours.
const NEXT_TRY_IS_DUE: &str = r#"(published_at IS NULL OR published_at <= DATE_SUB(
    UTC_TIMESTAMP(),
    INTERVAL LEAST(GREATEST(TIMESTAMPDIFF(SECOND, created_at, published_at), 60), 21600) SECOND
))"#;
/// Longest part of a provider's answer that an admin is shown.
const MAX_REASON_CHARS: usize = 300;

/// Given up only after an earlier try: an outage of our own must not count as a day of failures.
fn is_given_up(event: &outbox_events::Model, now: DateTime<Utc>) -> bool {
    event.published_at.is_some() && now - event.created_at >= Duration::hours(GIVE_UP_AFTER_HOURS)
}

fn is_stale_client_verified(event: &outbox_events::Model, stale_before: DateTime<Utc>) -> bool {
    event.status == OutboxStatus::ClientVerified
        && event
            .published_at
            .map(|ts| ts < stale_before)
            .unwrap_or(false)
}

/// Process up to `limit` due outbox events: deliver each (stub or real email/SMS), then mark processed.
/// Idempotent: each event_id is processed once; after status = processed it is never selected again.
pub async fn process_pending_outbox_events(
    db: &DatabaseConnection,
    limit: u64,
) -> Result<usize, Status> {
    let reclaim_timeout_minutes = crate::order_policy::outbox_reclaim_timeout_minutes();
    let stale_before = Utc::now() - Duration::minutes(reclaim_timeout_minutes);
    let pending = outbox_events::Entity::find()
        .filter(
            Condition::any()
                .add(
                    Condition::all()
                        .add(outbox_events::Column::Status.eq(OutboxStatus::Pending))
                        .add(Expr::cust(NEXT_TRY_IS_DUE)),
                )
                .add(
                    Condition::all()
                        .add(outbox_events::Column::Status.eq(OutboxStatus::ClientVerified))
                        .add(outbox_events::Column::PublishedAt.lt(stale_before)),
                ),
        )
        .order_by_asc(outbox_events::Column::CreatedAt)
        .limit(limit)
        .all(db)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    let stale_client_verified_count = pending
        .iter()
        .filter(|row| is_stale_client_verified(row, stale_before))
        .count();
    if stale_client_verified_count > 0 {
        warn!(
            stale_client_verified_count,
            reclaim_timeout_minutes, "outbox: reclaiming stale client_verified events"
        );
    }

    let mut processed_count = 0;
    for row in pending {
        let claimable =
            row.status == OutboxStatus::Pending || is_stale_client_verified(&row, stale_before);
        if !claimable {
            continue;
        }

        // Claim first in a short transaction.
        let claim_txn = db.begin().await.map_err(map_db_error_to_status)?;
        let claim = claim_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE OutboxEvents
                   SET status = 'client_verified',
                       published_at = UTC_TIMESTAMP()
                   WHERE event_id = ?
                     AND (
                         status = 'pending'
                         OR (
                             status = 'client_verified'
                             AND published_at IS NOT NULL
                             AND published_at < DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE)
                         )
                     )"#,
                [row.event_id.into(), reclaim_timeout_minutes.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if claim.rows_affected() != 1 {
            claim_txn.rollback().await.ok();
            continue;
        }
        claim_txn.commit().await.map_err(map_db_error_to_status)?;

        // Deliver only after durable claim commit.
        if let Err(e) = delivery::deliver_event(db, &row).await {
            let given_up = is_given_up(&row, Utc::now());
            warn!(
                event_id = row.event_id,
                event_type = row.event_type,
                error = %e.message(),
                given_up,
                "outbox: delivery failed"
            );
            let sql = if given_up {
                "UPDATE OutboxEvents SET status = 'failed' WHERE event_id = ? AND status = 'client_verified'"
            } else {
                "UPDATE OutboxEvents SET status = 'pending' WHERE event_id = ? AND status = 'client_verified'"
            };
            let fail_txn = db.begin().await.map_err(map_db_error_to_status)?;
            fail_txn
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::MySql,
                    sql,
                    [row.event_id.into()],
                ))
                .await
                .map_err(map_db_error_to_status)?;
            if given_up {
                tell_admin_it_was_given_up(&fail_txn, &row, e.message()).await?;
            }
            fail_txn.commit().await.map_err(map_db_error_to_status)?;
            continue;
        }

        let success_txn = db.begin().await.map_err(map_db_error_to_status)?;
        let updated = success_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE OutboxEvents
                   SET status = 'processed',
                       published_at = UTC_TIMESTAMP()
                   WHERE event_id = ?
                     AND status = 'client_verified'"#,
                [row.event_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if updated.rows_affected() != 1 {
            success_txn.rollback().await.ok();
            continue;
        }
        success_txn.commit().await.map_err(map_db_error_to_status)?;
        processed_count += 1;
    }

    Ok(processed_count)
}

/// A message to the admins that failed is only logged: one about it would fail the same way.
async fn tell_admin_it_was_given_up(
    txn: &DatabaseTransaction,
    event: &outbox_events::Model,
    reason: &str,
) -> Result<(), Status> {
    if matches!(
        event.event_type.as_str(),
        ADMIN_ORDER_EMAIL | ADMIN_ORDER_PUSH
    ) {
        error!(
            event_id = event.event_id,
            event_type = event.event_type,
            "outbox: an admin alert could not be delivered and was given up"
        );
        return Ok(());
    }
    let reason: String = reason.chars().take(MAX_REASON_CHARS).collect();
    if event.event_type == INVOICE_REQUESTED {
        return enqueue_admin_notice(
            txn,
            "An invoice could not be made",
            &format!(
                "The invoice for order {} failed for a day, so we stopped trying. The order and \
                 its payment are saved, but there is no invoice to download. The last error was: \
                 {reason}",
                event.aggregate_id
            ),
        )
        .await;
    }
    enqueue_admin_notice(
        txn,
        "An email could not be sent",
        &format!(
            "The \"{}\" email for {} {} failed for a day, so we stopped trying. Contact the \
             customer another way if it matters. The last answer was: {reason}",
            event.event_type, event.aggregate_type, event.aggregate_id
        ),
    )
    .await
}
