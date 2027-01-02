use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::order_events::create_order_event;
use crate::order_state_machine::{self, OrderState};
use crate::procedures::unpaid_order_cart_return;
use crate::razorpay::{self, OrderPaymentLookupError, OrderPaymentState};
use chrono::{DateTime, Duration, Utc};
use core_db_entities::entity::sea_orm_active_enums::{
    FulfillmentStatus, PaymentStatus, Status as PaymentIntentStatus,
};
use core_db_entities::entity::{order_status, orders, payment_intents};
use proto::proto::core::CreateOrderEventRequest;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, QueryFilter, QuerySelect, Statement, TransactionTrait,
};
use tonic::{Request, Status};
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpirySkipReason {
    IntentNotExpired,
    IntentAlreadySettled,
    MissingOrder,
    CodOrder,
    CapturedOrder,
    NonPendingOrderState,
    FulfillmentAlreadyStarted,
}

impl ExpirySkipReason {
    fn as_str(self) -> &'static str {
        match self {
            ExpirySkipReason::IntentNotExpired => "intent_not_expired",
            ExpirySkipReason::IntentAlreadySettled => "intent_already_settled",
            ExpirySkipReason::MissingOrder => "order_missing",
            ExpirySkipReason::CodOrder => "cod_order",
            ExpirySkipReason::CapturedOrder => "captured_order",
            ExpirySkipReason::NonPendingOrderState => "non_pending_order_state",
            ExpirySkipReason::FulfillmentAlreadyStarted => "fulfillment_already_started",
        }
    }
}

/// If Razorpay can't be reached we don't know whether the customer paid, so keep the stock a
/// little longer. After this, release it anyway: a late capture still goes to manual review.
const LOOKUP_UNAVAILABLE_GRACE_MINUTES: i64 = 60;
/// An authorised payment is normally captured within minutes. Never hold stock for it past a day.
/// The same limit applies if Razorpay can't be reached about a payment the customer finished.
const AUTHORIZED_GRACE_MINUTES: i64 = 24 * 60;

#[derive(Debug, Default)]
struct ExpiryRunStats {
    claimed: u64,
    expired: u64,
    deferred: u64,
    paid: u64,
    skipped: u64,
    failed: u64,
}

fn is_prepaid_like(payment_method: Option<&str>) -> bool {
    !payment_method
        .unwrap_or("prepaid")
        .trim()
        .eq_ignore_ascii_case("cod")
}

fn is_system_expiry_eligible(
    order: &orders::Model,
    order_status_name: &str,
    intent: &payment_intents::Model,
    now: DateTime<Utc>,
) -> Result<(), ExpirySkipReason> {
    if !matches!(
        intent.status,
        PaymentIntentStatus::Pending
            // The customer finished paying, but Razorpay never confirmed it.
            | PaymentIntentStatus::ClientVerified
            // The payment check gave up (see `commerce_reconciliation`).
            | PaymentIntentStatus::NeedsReview
    ) {
        return Err(ExpirySkipReason::IntentAlreadySettled);
    }
    if intent.expires_at >= now {
        return Err(ExpirySkipReason::IntentNotExpired);
    }
    if !is_prepaid_like(order.payment_method.as_deref()) {
        return Err(ExpirySkipReason::CodOrder);
    }
    if matches!(order.payment_status, Some(PaymentStatus::Captured)) {
        return Err(ExpirySkipReason::CapturedOrder);
    }
    if !matches!(order.fulfillment_status, FulfillmentStatus::NotCreated) {
        return Err(ExpirySkipReason::FulfillmentAlreadyStarted);
    }
    let pending_state = order_status_name.eq_ignore_ascii_case("active_sale")
        || order_status_name.eq_ignore_ascii_case("pending")
        // Still unpaid (checked above) with some lines cancelled: the rest must be released too.
        || order_status_name.eq_ignore_ascii_case("partially_cancelled");
    if !pending_state {
        return Err(ExpirySkipReason::NonPendingOrderState);
    }
    Ok(())
}

async fn mark_intent_failed(
    txn: &sea_orm::DatabaseTransaction,
    intent_id: i64,
) -> Result<(), Status> {
    let Some(intent) = payment_intents::Entity::find_by_id(intent_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
    else {
        return Ok(());
    };
    if !matches!(
        intent.status,
        PaymentIntentStatus::Pending
            | PaymentIntentStatus::ClientVerified
            | PaymentIntentStatus::NeedsReview
    ) {
        return Ok(());
    }
    let mut active = intent.into_active_model();
    active.status = ActiveValue::Set(PaymentIntentStatus::Failed);
    active.update(txn).await.map_err(map_db_error_to_status)?;
    Ok(())
}

async fn fail_open_intents_for_order(
    txn: &sea_orm::DatabaseTransaction,
    order_id: i64,
) -> Result<(), Status> {
    txn.execute_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        r#"UPDATE PaymentIntents
           SET status = 'failed'
           WHERE order_id = ?
             AND status IN ('pending', 'client_verified', 'needs_review')"#,
        [order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

async fn load_order_status_name(
    txn: &sea_orm::DatabaseTransaction,
    status_id: i64,
) -> Result<String, Status> {
    order_status::Entity::find_by_id(status_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .map(|row| row.status_name)
        .ok_or_else(|| Status::internal(format!("OrderStatus {} not found", status_id)))
}

async fn claim_expired_pending_intent_ids(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<Vec<i64>, Status> {
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT intent_id
               FROM PaymentIntents pi
               JOIN Orders o ON o.OrderID = pi.order_id
               JOIN OrderStatus os ON os.StatusID = o.StatusID
               WHERE pi.status IN ('pending', 'client_verified', 'needs_review')
                 AND pi.expires_at < ?
                 AND pi.order_id IS NOT NULL
                 AND LOWER(COALESCE(o.payment_method, 'prepaid')) <> 'cod'
                 AND COALESCE(o.payment_status, 'pending') <> 'captured'
                 AND o.fulfillment_status = 'not_created'
                 AND os.StatusName IN ('active_sale', 'pending', 'partially_cancelled')
               ORDER BY pi.expires_at ASC
               LIMIT ?
               "#,
            [
                Utc::now().into(),
                i64::try_from(batch_limit).unwrap_or(i64::MAX).into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let mut ids = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(intent_id) = row.try_get::<i64>("", "intent_id") {
            ids.push(intent_id);
        }
    }
    Ok(ids)
}

async fn system_expire_stale_unpaid_order(
    txn: &sea_orm::DatabaseTransaction,
    intent: &payment_intents::Model,
) -> Result<bool, Status> {
    let now = Utc::now();
    let Some(order_id) = intent.order_id else {
        mark_intent_failed(txn, intent.intent_id).await?;
        return Ok(false);
    };

    let Some(order) = orders::Entity::find_by_id(order_id)
        .lock(sea_orm::sea_query::LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
    else {
        warn!(
            intent_id = intent.intent_id,
            order_id,
            skip_reason = ExpirySkipReason::MissingOrder.as_str(),
            "stale_order_expiry: order missing for expired intent; marking intent failed"
        );
        mark_intent_failed(txn, intent.intent_id).await?;
        return Ok(false);
    };

    // The candidate was read without a lock. Capture and callback handlers lock the order
    // before the intent, so reload the intent under the same lock order before releasing stock.
    let Some(current_intent) = payment_intents::Entity::find_by_id(intent.intent_id)
        .lock(sea_orm::sea_query::LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
    else {
        return Ok(false);
    };
    // The customer may have finished paying after we asked Razorpay. Ask again on the next run.
    if current_intent.order_id != Some(order_id)
        || current_intent.status != intent.status
        || current_intent.razorpay_payment_id != intent.razorpay_payment_id
    {
        return Ok(false);
    }
    let from_status_name = load_order_status_name(txn, order.status_id).await?;
    if let Err(reason) = is_system_expiry_eligible(&order, &from_status_name, &current_intent, now)
    {
        warn!(
            intent_id = intent.intent_id,
            order_id,
            skip_reason = reason.as_str(),
            "stale_order_expiry: skipped system expiry for expired intent"
        );
        return Ok(false);
    }

    if unpaid_order_cart_return::is_unpaid_prepaid_order(txn, &order, &from_status_name).await? {
        unpaid_order_cart_return::return_active_items_to_cart(txn, &order).await?;
    }

    txn.execute_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        r#"UPDATE OrderDetails
           SET item_status = 'cancelled',
               cancelled_at = COALESCE(cancelled_at, UTC_TIMESTAMP())
           WHERE OrderID = ?
             AND item_status = 'active'"#,
        [order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;

    crate::cancellation_saga::restore_inventory_once(txn, order_id).await?;

    order_state_machine::transition_order_status(
        txn,
        order_id,
        OrderState::Cancelled,
        "system_unpaid_order_expired",
        "system",
        Some("System expired stale unpaid prepaid checkout and released inventory"),
        Some(PaymentStatus::Failed),
    )
    .await?;

    fail_open_intents_for_order(txn, order_id).await?;

    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id,
            event_type: "stale_unpaid_expiry_applied".to_string(),
            from_status: Some(from_status_name),
            to_status: Some("cancelled".to_string()),
            actor_type: "system".to_string(),
            message: Some("Stale unpaid prepaid order expired by system".to_string()),
        }),
    )
    .await;

    Ok(true)
}

fn within_grace(expires_at: DateTime<Utc>, now: DateTime<Utc>, grace_minutes: i64) -> bool {
    now < expires_at + Duration::minutes(grace_minutes)
}

#[derive(Debug, PartialEq, Eq)]
enum ReleaseDecision {
    Release,
    Defer,
}

fn decide_release(
    lookup: &Result<OrderPaymentState, OrderPaymentLookupError>,
    customer_finished_paying: bool,
    expires_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> ReleaseDecision {
    let defer = match lookup {
        // The caller records captures as paid; if that failed, never release the stock.
        Ok(OrderPaymentState::Captured(_)) => true,
        Ok(OrderPaymentState::Authorized) => {
            within_grace(expires_at, now, AUTHORIZED_GRACE_MINUTES)
        }
        Err(OrderPaymentLookupError::Unavailable) => {
            let grace = if customer_finished_paying {
                AUTHORIZED_GRACE_MINUTES
            } else {
                LOOKUP_UNAVAILABLE_GRACE_MINUTES
            };
            within_grace(expires_at, now, grace)
        }
        Ok(OrderPaymentState::Unpaid)
        | Err(OrderPaymentLookupError::NotConfigured | OrderPaymentLookupError::UnknownOrder) => {
            false
        }
    };
    if defer {
        ReleaseDecision::Defer
    } else {
        ReleaseDecision::Release
    }
}

pub(crate) async fn record_capture(
    db: &DatabaseConnection,
    payment: &razorpay::PaymentEvidence,
) -> Result<(), Status> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    match crate::handlers::payment_intents::capture_evidence::apply_captured_evidence(
        &txn,
        &payment.order_id,
        &payment.id,
        payment.amount,
        &payment.currency,
    )
    .await
    {
        Ok(()) => txn.commit().await.map_err(map_db_error_to_status),
        Err(err) => {
            txn.rollback().await.map_err(map_db_error_to_status)?;
            Err(err)
        }
    }
}

/// Each order gets its own transaction, so one failure can't leave another half cancelled.
async fn expire_one(
    db: &DatabaseConnection,
    intent: &payment_intents::Model,
) -> Result<bool, Status> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    match system_expire_stale_unpaid_order(&txn, intent).await {
        Ok(expired) => {
            txn.commit().await.map_err(map_db_error_to_status)?;
            Ok(expired)
        }
        Err(err) => {
            txn.rollback().await.map_err(map_db_error_to_status)?;
            Err(err)
        }
    }
}

pub async fn expire_stale_pending_orders(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<u64, Status> {
    let mut stats = ExpiryRunStats::default();
    let claimed_intent_ids = claim_expired_pending_intent_ids(db, batch_limit).await?;
    stats.claimed = claimed_intent_ids.len() as u64;
    info!(
        claimed = stats.claimed,
        "stale_order_expiry: selected expired unpaid prepaid intent candidates"
    );
    if claimed_intent_ids.is_empty() {
        return Ok(0);
    }

    let expired_intents = payment_intents::Entity::find()
        .filter(payment_intents::Column::IntentId.is_in(claimed_intent_ids))
        .all(db)
        .await
        .map_err(map_db_error_to_status)?;

    let mut provider_down = false;
    for intent in expired_intents {
        // The webhook may be late. Ask Razorpay before giving away stock that was paid for.
        // This runs outside any transaction, so no row is locked during the network call.
        let lookup = if provider_down {
            Err(OrderPaymentLookupError::Unavailable)
        } else {
            razorpay::fetch_order_payment_state(&intent.razorpay_order_id).await
        };
        if matches!(lookup, Err(OrderPaymentLookupError::Unavailable)) {
            provider_down = true;
        }
        if let Ok(OrderPaymentState::Captured(payment)) = &lookup {
            match record_capture(db, payment).await {
                Ok(()) => stats.paid += 1,
                Err(err) => {
                    stats.failed += 1;
                    warn!(
                        intent_id = intent.intent_id,
                        order_id = ?intent.order_id,
                        error = %err,
                        "stale_order_expiry: captured payment could not be recorded; keeping stock"
                    );
                }
            }
            continue;
        }
        let finished_paying = intent.razorpay_payment_id.is_some();
        if decide_release(&lookup, finished_paying, intent.expires_at, Utc::now())
            == ReleaseDecision::Defer
        {
            stats.deferred += 1;
            continue;
        }
        match expire_one(db, &intent).await {
            Ok(true) => stats.expired += 1,
            Ok(false) => stats.skipped += 1,
            Err(err) => {
                stats.failed += 1;
                warn!(
                    intent_id = intent.intent_id,
                    order_id = ?intent.order_id,
                    error = %err,
                    "stale_order_expiry: system expiry failed for candidate intent"
                );
            }
        }
    }

    info!(
        claimed = stats.claimed,
        expired = stats.expired,
        paid = stats.paid,
        deferred = stats.deferred,
        skipped = stats.skipped,
        failed = stats.failed,
        "stale_order_expiry: run completed"
    );
    Ok(stats.expired)
}

#[cfg(test)]
mod tests {
    use super::{
        decide_release, is_prepaid_like, is_system_expiry_eligible, ExpirySkipReason,
        ReleaseDecision,
    };
    use crate::razorpay::{OrderPaymentLookupError, OrderPaymentState};
    use chrono::{Duration, Utc};
    use core_db_entities::entity::sea_orm_active_enums::{
        FulfillmentStatus, PaymentStatus, Status as PaymentIntentStatus,
    };
    use core_db_entities::entity::{orders, payment_intents};

    fn sample_order(
        payment_method: Option<&str>,
        payment_status: Option<PaymentStatus>,
        fulfillment_status: FulfillmentStatus,
    ) -> orders::Model {
        let now = Utc::now();
        orders::Model {
            order_id: 1,
            order_number: None,
            public_order_ref: "SUD-TEST-REF".to_string(),
            user_id: 1,
            order_date: now,
            created_at: now,
            cancel_window_ends_at: Some(now - Duration::hours(2)),
            earliest_booking_at: None,
            pickup_target_at: None,
            pickup_target_reason: None,
            pickup_target_set_by: None,
            pickup_target_updated_at: None,
            shipping_address_id: 1,
            total_amount: None,
            status_id: 1,
            payment_status,
            payment_method: payment_method.map(|v| v.to_string()),
            currency: Some("INR".to_string()),
            updated_at: Some(now),
            subtotal_minor: 1_000,
            items_total_minor_before_discount: Some(1_000),
            shipping_minor: Some(0),
            shipping_charge_minor: Some(0),
            tax_total_minor: Some(0),
            discount_total_minor: Some(0),
            items_total_minor_after_discount: Some(1_000),
            grand_total_minor: 1_000,
            applied_coupon_id: None,
            applied_coupon_code: None,
            applied_discount_paise: None,
            refund_settlement_status: None,
            fulfillment_status,
            invoice_id: None,
            invoice_number: None,
            invoice_generated_at: None,
            invoice_storage_path: None,
        }
    }

    fn sample_intent(
        status: PaymentIntentStatus,
        expires_at: chrono::DateTime<Utc>,
    ) -> payment_intents::Model {
        payment_intents::Model {
            intent_id: 1,
            razorpay_order_id: "order_test_1".to_string(),
            order_id: Some(1),
            active_order_id: Some(1),
            user_id: Some(1),
            amount_paise: 1_000,
            currency: Some("INR".to_string()),
            status,
            razorpay_payment_id: None,
            metadata: None,
            created_at: Some(Utc::now()),
            expires_at,
            gateway_fee_paise: None,
            gateway_tax_paise: None,
        }
    }

    #[test]
    fn prepaid_like_treats_non_cod_as_prepaid() {
        assert!(is_prepaid_like(Some("prepaid")));
        assert!(is_prepaid_like(Some("razorpay")));
        assert!(is_prepaid_like(None));
        assert!(!is_prepaid_like(Some("cod")));
    }

    #[test]
    fn expiry_eligibility_ignores_cancel_window_and_allows_stale_prepaid() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::NotCreated,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::hours(1));
        assert!(
            is_system_expiry_eligible(&order, "active_sale", &intent, now).is_ok(),
            "stale unpaid prepaid order should be eligible regardless of cancel window timestamps"
        );
    }

    #[test]
    fn expiry_releases_the_rest_of_a_partially_cancelled_unpaid_order() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::NotCreated,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::minutes(1));
        assert!(is_system_expiry_eligible(&order, "partially_cancelled", &intent, now).is_ok());
    }

    #[test]
    fn stock_is_released_only_when_no_payment_can_be_in_flight() {
        use ReleaseDecision::{Defer, Release};
        let now = Utc::now();
        let just_expired = now - Duration::minutes(1);
        let long_expired = now - Duration::hours(25);
        for (lookup, soon, later) in [
            (Ok(OrderPaymentState::Unpaid), Release, Release),
            (Ok(OrderPaymentState::Authorized), Defer, Release),
            (Err(OrderPaymentLookupError::Unavailable), Defer, Release),
            (Err(OrderPaymentLookupError::UnknownOrder), Release, Release),
            (
                Err(OrderPaymentLookupError::NotConfigured),
                Release,
                Release,
            ),
        ] {
            assert_eq!(
                decide_release(&lookup, false, just_expired, now),
                soon,
                "{lookup:?}"
            );
            assert_eq!(
                decide_release(&lookup, false, long_expired, now),
                later,
                "{lookup:?}"
            );
        }
    }

    #[test]
    fn expiry_rejects_cod_order() {
        let now = Utc::now();
        let order = sample_order(
            Some("cod"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::NotCreated,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::hours(1));
        assert_eq!(
            is_system_expiry_eligible(&order, "active_sale", &intent, now),
            Err(ExpirySkipReason::CodOrder)
        );
    }

    #[test]
    fn expiry_rejects_captured_order() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Captured),
            FulfillmentStatus::NotCreated,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::hours(1));
        assert_eq!(
            is_system_expiry_eligible(&order, "active_sale", &intent, now),
            Err(ExpirySkipReason::CapturedOrder)
        );
    }

    #[test]
    fn expiry_rejects_non_pending_order_status() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::NotCreated,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::hours(1));
        assert_eq!(
            is_system_expiry_eligible(&order, "confirmed", &intent, now),
            Err(ExpirySkipReason::NonPendingOrderState)
        );
    }

    #[test]
    fn expiry_rejects_when_fulfillment_already_started() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::InTransit,
        );
        let intent = sample_intent(PaymentIntentStatus::Pending, now - Duration::hours(1));
        assert_eq!(
            is_system_expiry_eligible(&order, "active_sale", &intent, now),
            Err(ExpirySkipReason::FulfillmentAlreadyStarted)
        );
    }

    #[test]
    fn expiry_takes_unconfirmed_intents_only_after_the_hold() {
        let now = Utc::now();
        let order = sample_order(
            Some("prepaid"),
            Some(PaymentStatus::Pending),
            FulfillmentStatus::NotCreated,
        );
        let fresh = sample_intent(PaymentIntentStatus::Pending, now + Duration::minutes(1));
        assert_eq!(
            is_system_expiry_eligible(&order, "active_sale", &fresh, now),
            Err(ExpirySkipReason::IntentNotExpired)
        );

        for (status, expected) in [
            (PaymentIntentStatus::Pending, Ok(())),
            (PaymentIntentStatus::ClientVerified, Ok(())),
            (PaymentIntentStatus::NeedsReview, Ok(())),
            (
                PaymentIntentStatus::Processed,
                Err(ExpirySkipReason::IntentAlreadySettled),
            ),
            (
                PaymentIntentStatus::Failed,
                Err(ExpirySkipReason::IntentAlreadySettled),
            ),
        ] {
            let intent = sample_intent(status, now - Duration::minutes(1));
            assert_eq!(
                is_system_expiry_eligible(&order, "active_sale", &intent, now),
                expected
            );
        }
    }
}
