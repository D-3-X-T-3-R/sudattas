//! Database-backed proofs for the refund, payment, coupon, exchange and stock fixes.
use super::*;
use core_operations::handlers::refunds::resolve_refund_attempt_needs_review;
use proto::proto::core::ResolveRefundAttemptNeedsReviewRequest;

pub(super) async fn resolve_attempt(
    db: &DatabaseConnection,
    attempt_id: i64,
    resolution: &str,
) -> Result<(), tonic::Status> {
    let txn = db.begin().await.unwrap();
    resolve_refund_attempt_needs_review(
        &txn,
        Request::new(ResolveRefundAttemptNeedsReviewRequest {
            attempt_id,
            resolution: resolution.into(),
            actor_id: "1".into(),
        }),
    )
    .await?;
    txn.commit().await.unwrap();
    Ok(())
}

async fn settlement_status(db: &DatabaseConnection, order: i64) -> Option<String> {
    let order = orders::Entity::find_by_id(order).one(db).await.unwrap();
    order.unwrap().refund_settlement_status
}

pub(super) async fn attempts_of(db: &DatabaseConnection, order: i64) -> Vec<(i64, i64, String)> {
    use core_db_entities::entity::refund_attempts;
    refund_attempts::Entity::find()
        .filter(refund_attempts::Column::OrderId.eq(order))
        .all(db)
        .await
        .unwrap()
        .into_iter()
        .map(|a| (a.attempt_id, a.amount_sent_to_gateway_paise, a.status))
        .collect()
}

// ---- H14: Retry works after a clear refusal and never repeats an unknown one. ----

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h14_retry_after_a_clear_refusal_sends_the_refund_again() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().refuse_refunds = Some((400, "BAD_REQUEST_ERROR"));
    worker(&db).await;
    let refused = attempt(&db, id).await;
    assert_eq!(refused.status, "needs_review");
    assert!(
        refused
            .provider_error
            .as_deref()
            .is_some_and(|e| e.contains("enough balance")),
        "the admin needs Razorpay's reason: {:?}",
        refused.provider_error
    );
    worker(&db).await;
    assert_eq!(
        p.state.lock().unwrap().refunds.len(),
        1,
        "a refusal waits for the admin"
    );

    p.state.lock().unwrap().refuse_refunds = None;
    resolve_attempt(&db, id, "retry").await.unwrap();
    worker(&db).await;
    assert_eq!(attempt(&db, id).await.status, "processed");
    refund_totals(&db, &f, 1, 1000).await;
    let keys = p.state.lock().unwrap().refunds.clone();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], keys[1], "both tries carry the same key");
}

/// The answer was lost, so Retry may only look the refund up.
#[tokio::test]
#[ignore = "exclusive isolated MySQL; loopback provider timeout (~15s)"]
async fn h14_retry_after_a_timeout_looks_the_refund_up_and_never_sends_it_again() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().timeout_refund_once = true;
    worker(&db).await;
    assert_eq!(attempt(&db, id).await.status, "needs_review");

    // Razorpay lists only somebody else's refund of the same amount: not ours.
    let refund = |gateway: &str, key: &str| {
        json!({"id":gateway,"payment_id":f.payment,"amount":1000,
            "currency":"INR","status":"processed","notes":{"refund_key":key}})
    };
    p.state.lock().unwrap().listed_refunds = vec![refund("rfnd_other", "something_else")];
    resolve_attempt(&db, id, "retry").await.unwrap();
    worker(&db).await;
    assert_eq!(attempt(&db, id).await.status, "needs_review");
    refund_totals(&db, &f, 0, 0).await;

    let key = attempt(&db, id).await.idempotency_key;
    let ours = format!("rfnd_{}", f.order);
    p.state
        .lock()
        .unwrap()
        .listed_refunds
        .push(refund(&ours, &key));
    resolve_attempt(&db, id, "retry").await.unwrap();
    worker(&db).await;
    let found = attempt(&db, id).await;
    assert_eq!(found.status, "processed");
    assert_eq!(found.gateway_refund_id, Some(ours));
    refund_totals(&db, &f, 1, 1000).await;
    assert_eq!(
        p.state.lock().unwrap().refunds.len(),
        1,
        "an unknown outcome must never be sent twice"
    );
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h14_unclear_answers_are_never_sent_again() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    // An outage, a request still running, and an error page that is not Razorpay's.
    for answer in [
        (502, "GATEWAY_ERROR"),
        (409, "BAD_REQUEST_ERROR"),
        (400, "SOMETHING_ELSE"),
    ] {
        let f = paid_fixture(&db).await;
        let id = queue_refund(&db, &f).await;
        p.state.lock().unwrap().refunds.clear();
        p.state.lock().unwrap().refuse_refunds = Some(answer);
        worker(&db).await;
        p.state.lock().unwrap().refuse_refunds = None;
        resolve_attempt(&db, id, "retry").await.unwrap();
        worker(&db).await;
        assert_eq!(attempt(&db, id).await.status, "needs_review", "{answer:?}");
        assert_eq!(p.state.lock().unwrap().refunds.len(), 1, "{answer:?}");
    }
}

/// Razorpay accepted the refund and later reported that it failed: that needs a new refund.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h14_retry_after_an_accepted_refund_failed_starts_a_new_one() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().refund_pending = true;
    worker(&db).await;
    let first = attempt(&db, id).await.gateway_refund_id.unwrap();
    let body = json!({"event":"refund.failed","payload":{"refund":{"entity":{
        "id":first,"payment_id":f.payment,"amount":1000,"currency":"INR","status":"failed"}}}});
    ingest(&db, webhook_request(body, &format!("failed_{}", f.order)))
        .await
        .unwrap();
    assert_eq!(attempt(&db, id).await.status, "needs_review");

    // While it waits for the admin, settling again must not queue a second refund.
    let txn = db.begin().await.unwrap();
    core_operations::cancellation_saga::run_order_settlement(&txn, f.order)
        .await
        .unwrap();
    txn.commit().await.unwrap();
    assert_eq!(attempts_of(&db, f.order).await.len(), 1);

    p.state.lock().unwrap().refund_pending = false;
    resolve_attempt(&db, id, "retry").await.unwrap();
    worker(&db).await;
    let after = attempt(&db, id).await;
    assert_eq!(after.status, "processed");
    assert_ne!(after.gateway_refund_id, Some(first));
    assert_eq!(p.state.lock().unwrap().refunds.len(), 2);
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_processed")
    );
}

// ---- H15: "Mark settled" records the money, so later refunds on the order still work. ----

/// A paid order of 1000 with lines of 400 and 600, and a refused refund for the first line.
async fn refused_partial_refund(
    db: &DatabaseConnection,
    p: &Provider,
) -> (PaymentFixture, i64, i64) {
    let f = paid_fixture(db).await;
    let (first, second) = critical_fixes::split_into_two_lines(db, f.order).await;
    critical_fixes::cancel_line_and_settle(db, f.order, first).await;
    p.state.lock().unwrap().refuse_refunds = Some((400, "BAD_REQUEST_ERROR"));
    worker(db).await;
    p.state.lock().unwrap().refuse_refunds = None;
    let attempts = attempts_of(db, f.order).await;
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].2, "needs_review");
    (f, attempts[0].0, second)
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h15_an_item_cancelled_after_mark_settled_is_still_refunded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id, second) = refused_partial_refund(&db, &p).await;

    resolve_attempt(&db, id, "mark_settled").await.unwrap();
    assert_eq!(attempt(&db, id).await.status, "resolved");
    refund_totals(&db, &f, 1, 400).await;
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_processed")
    );

    critical_fixes::cancel_line_and_settle(&db, f.order, second).await;
    worker(&db).await;
    refund_totals(&db, &f, 2, 1000).await;
    assert_eq!(p.state.lock().unwrap().refunds.len(), 2);
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h15_an_item_cancelled_before_mark_settled_is_refunded_by_it() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id, second) = refused_partial_refund(&db, &p).await;
    critical_fixes::cancel_line_and_settle(&db, f.order, second).await;
    assert_eq!(attempts_of(&db, f.order).await.len(), 1);

    resolve_attempt(&db, id, "mark_settled").await.unwrap();
    let attempts = attempts_of(&db, f.order).await;
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[1].1, 600, "only the rest is sent");
    worker(&db).await;
    refund_totals(&db, &f, 2, 1000).await;
}

/// The admin already typed the refund into the ledger, then presses Mark settled as well.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h15_mark_settled_does_not_count_money_already_recorded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id, _) = refused_partial_refund(&db, &p).await;
    let txn = db.begin().await.unwrap();
    core_operations::handlers::refunds::create_refund(
        &txn,
        Request::new(proto::proto::core::CreateRefundRequest {
            order_id: f.order,
            gateway_refund_id: format!("bank_{}", f.order),
            amount_paise: 400,
            currency: None,
            line_items_refunded_json: None,
        }),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    resolve_attempt(&db, id, "mark_settled").await.unwrap();
    refund_totals(&db, &f, 1, 400).await;
}

/// The refund was in Razorpay after all, and its webhook arrives after Mark settled.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h15_a_late_webhook_for_a_settled_refund_is_not_counted_twice() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id, _) = refused_partial_refund(&db, &p).await;
    resolve_attempt(&db, id, "mark_settled").await.unwrap();
    let gateway = format!("rfnd_{}", f.order);
    refund_event(&db, &f, &gateway, 400, "processed").await;
    refund_event(&db, &f, &gateway, 400, "processed").await;
    refund_totals(&db, &f, 1, 400).await;
    assert_eq!(
        attempt(&db, id).await.gateway_refund_id.as_deref(),
        Some(gateway.as_str())
    );
}

/// Mark settled on the whole order closes it like any other full refund.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h15_mark_settled_for_the_whole_order_marks_it_refunded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().refuse_refunds = Some((400, "BAD_REQUEST_ERROR"));
    worker(&db).await;
    let tries = attempt(&db, id).await.attempt_count;
    resolve_attempt(&db, id, "mark_settled").await.unwrap();
    assert_eq!(attempt(&db, id).await.attempt_count, tries, "not a retry");
    refund_totals(&db, &f, 1, 1000).await;
    assert_eq!(order_status(&db, f.order).await, "refunded");
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_processed")
    );
    assert_eq!(attempts_of(&db, f.order).await.len(), 1);
}

// ---- H12: a paid coupon order is never stuck, and cancelling one under review refunds it. ----

async fn limit_coupon(db: &DatabaseConnection, coupon: i64, total: Option<i32>, each: Option<i32>) {
    run_sql(
        db,
        "UPDATE Coupons SET usage_limit = ?, max_uses_per_customer = ? WHERE coupon_id = ?",
        vec![total.into(), each.into(), coupon.into()],
    )
    .await;
}

/// A new customer's checkout with this coupon.
async fn coupon_checkout(db: &DatabaseConnection, code: &str) -> (PlaceOrderRequest, i64) {
    let (mut payload, variant) = checkout_fixture(db).await;
    payload.coupon_code = Some(code.into());
    (payload, variant)
}

fn unique_code(prefix: &str) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string().to_uppercase();
    format!("{prefix}{}", &id[..12])
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h12_only_one_of_two_customers_gets_the_last_coupon_use() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let code = unique_code("LAST");
    let coupon = audience_coupon(&db, &code, false, None).await;
    limit_coupon(&db, coupon, Some(1), None).await;

    // Both at once: the coupon is held for whoever is first.
    let (a, _) = coupon_checkout(&db, &code).await;
    let (b, _) = coupon_checkout(&db, &code).await;
    let keys = [uuid::Uuid::new_v4(), uuid::Uuid::new_v4()].map(|k| k.to_string());
    let (a, b) = tokio::join!(checkout(&db, a, &keys[0]), checkout(&db, b, &keys[1]));
    let mut discounted = Vec::new();
    for order in [a, b].into_iter().flatten() {
        if discount_of(&db, order).await > 0 {
            discounted.push(order);
        }
    }
    assert_eq!(discounted.len(), 1, "one use was left");

    // A third customer is told before paying, and gets it once the hold is given up.
    let (third, _) = coupon_checkout(&db, &code).await;
    assert!(!offered(&db, third.user_id, &code).await);
    assert_eq!(
        apply_reason(&db, third.user_id, &code).await,
        "Coupon usage limit reached"
    );
    cancel(&db, discounted[0], None).await.unwrap();
    assert_eq!(apply_reason(&db, third.user_id, &code).await, "OK");
}

/// The admin lowers the limit while two discounted orders are being paid.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h12_a_paid_order_keeps_its_coupon_even_past_the_limit() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let code = unique_code("PAID");
    let coupon = audience_coupon(&db, &code, false, None).await;
    let mut held = Vec::new();
    for _ in 0..2 {
        let (payload, variant) = coupon_checkout(&db, &code).await;
        held.push(held_order_for(&db, payload, variant).await.order);
    }
    limit_coupon(&db, coupon, Some(1), None).await;
    for order in held {
        pay(&db, order).await;
        assert_eq!(order_status(&db, order).await, "confirmed");
    }
    assert_eq!(count(&db, COUPON_USED, coupon).await, 2);
}

/// A paid order that was sent to review, as an exhausted coupon used to do.
async fn paid_order_under_review(db: &DatabaseConnection) -> (PaymentFixture, i64) {
    let f = paid_fixture(db).await;
    let variant = count(
        db,
        "SELECT VariantID AS n FROM OrderDetails WHERE OrderID = ?",
        f.order,
    )
    .await;
    let txn = db.begin().await.unwrap();
    core_operations::order_state_machine::transition_order_status(
        &txn,
        f.order,
        core_operations::order_state_machine::OrderState::NeedsReview,
        "regression_review",
        "system",
        None,
        Some(PaymentStatus::NeedsReview),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    (f, variant)
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h12_cancelling_an_order_under_review_restocks_and_refunds_it() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for how in ["cancelled", "refunded", "customer"] {
        let (f, variant) = paid_order_under_review(&db).await;
        let before = stock(&db, variant).await;
        if how == "customer" {
            cancel(&db, f.order, Some(f.user)).await.unwrap();
        } else {
            let txn = db.begin().await.unwrap();
            core_operations::handlers::orders::resolve_needs_review(
                &txn,
                Request::new(proto::proto::core::ResolveNeedsReviewRequest {
                    order_id: f.order,
                    resolution: how.into(),
                    actor_id: "1".into(),
                }),
            )
            .await
            .unwrap();
            txn.commit().await.unwrap();
        }
        assert_eq!(stock(&db, variant).await, before + 1, "{how}");
        let attempts = attempts_of(&db, f.order).await;
        assert_eq!(attempts.len(), 1, "{how}: a refund must be queued");
        assert_eq!(attempts[0].1, 1000, "{how}");
        worker(&db).await;
        refund_totals(&db, &f, 1, 1000).await;
        assert_eq!(order_status(&db, f.order).await, "refunded", "{how}");
    }
}

/// Under review without any captured money: nothing to send, only stock to put back.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h12_an_unpaid_order_under_review_is_closed_without_a_refund() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for (how, status) in [("cancelled", "cancelled"), ("refunded", "refunded")] {
        let hold = held_order(&db).await;
        run_sql(
            &db,
            "UPDATE Orders SET StatusID = (SELECT StatusID FROM OrderStatus WHERE StatusName = 'needs_review' LIMIT 1) WHERE OrderID = ?",
            vec![hold.order.into()],
        )
        .await;
        let txn = db.begin().await.unwrap();
        core_operations::handlers::orders::resolve_needs_review(
            &txn,
            Request::new(proto::proto::core::ResolveNeedsReviewRequest {
                order_id: hold.order,
                resolution: how.into(),
                actor_id: "1".into(),
            }),
        )
        .await
        .unwrap();
        txn.commit().await.unwrap();
        assert_eq!(order_status(&db, hold.order).await, status);
        assert_eq!(stock(&db, hold.variant).await, 5);
        assert!(attempts_of(&db, hold.order).await.is_empty());
    }
}

// ---- H13: money captured on a cancelled order is returned. ----

async fn capture(db: &DatabaseConnection, f: &PaymentFixture) {
    let key = format!("cap_{}", uuid::Uuid::new_v4().simple());
    ingest(db, webhook_request(capture_body(f), &key))
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h13_money_captured_on_a_cancelled_order_is_refunded_once() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for how in ["expired", "expired, browser first", "customer cancelled"] {
        let hold = held_order(&db).await;
        let f = as_payment_fixture(&hold, 0);
        if how == "customer cancelled" {
            cancel(&db, hold.order, Some(hold.user)).await.unwrap();
        } else {
            hold_ended(&db, hold.order, 1).await;
            run_expiry(&db).await;
        }
        assert_eq!(order_status(&db, hold.order).await, "cancelled");
        if how == "expired, browser first" {
            callback(&db, &f).await.unwrap();
        }

        capture(&db, &f).await;
        capture(&db, &f).await;
        let intent = intent_of(&db, hold.order).await;
        assert_eq!(intent.razorpay_payment_id.as_ref(), Some(&f.payment));
        let attempts = attempts_of(&db, hold.order).await;
        assert_eq!(attempts.len(), 1, "{how}: exactly one refund is queued");
        assert_eq!(
            (attempts[0].1, attempts[0].2.as_str()),
            (1000, "pending_external")
        );
        worker(&db).await;
        refund_totals(&db, &f, 1, 1000).await;
        assert_eq!(order_status(&db, hold.order).await, "refunded", "{how}");
        assert_eq!(stock(&db, hold.variant).await, 5, "{how}: never sold again");
        assert_eq!(
            effects(&db, &f).await,
            (0, 0, 0),
            "{how}: no sale, invoice or order email"
        );
    }
}

/// The admin refunds it in the Razorpay dashboard before the queued refund runs.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h13_a_dashboard_refund_of_a_late_payment_is_accepted() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let hold = held_order(&db).await;
    let f = as_payment_fixture(&hold, 0);
    cancel(&db, hold.order, Some(hold.user)).await.unwrap();
    capture(&db, &f).await;
    refund_event(&db, &f, &format!("rfnd_{}", hold.order), 1000, "processed").await;
    worker(&db).await;
    refund_totals(&db, &f, 1, 1000).await;
    assert!(provider.state.lock().unwrap().refunds.is_empty());
}

/// Only the matching amount is returned by itself; anything else needs a person.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h13_a_mismatched_late_payment_still_goes_to_review() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    let f = as_payment_fixture(&hold, 0);
    cancel(&db, hold.order, Some(hold.user)).await.unwrap();
    let mut body = capture_body(&f);
    body["payload"]["payment"]["entity"]["amount"] = json!(999);
    ingest(&db, webhook_request(body, &format!("odd_{}", hold.order)))
        .await
        .unwrap();
    let attempts = attempts_of(&db, hold.order).await;
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].2, "needs_review", "an admin refunds it by hand");
    assert_eq!(
        intent_of(&db, hold.order).await.status,
        PaymentIntentStatus::NeedsReview
    );
}

/// One item is cancelled while the customer is paying for both.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn h13_paying_for_a_partly_cancelled_order_confirms_the_rest_and_refunds_the_item() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    let (first, _) = critical_fixes::split_into_two_lines(&db, f.order).await;
    let txn = db.begin().await.unwrap();
    ensure_order_status_row(&txn, "partially_cancelled").await;
    core_operations::handlers::orders::cancel_order_items(
        &txn,
        Request::new(proto::proto::core::CancelOrderItemsRequest {
            order_id: f.order,
            order_detail_ids: vec![first],
            acting_user_id: Some(f.user),
        }),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();

    capture(&db, &f).await;
    capture(&db, &f).await;
    assert_paid_once(&db, &f).await;
    assert_eq!(order_status(&db, f.order).await, "partially_cancelled");
    let attempts = attempts_of(&db, f.order).await;
    assert_eq!(attempts.len(), 1, "the cancelled item is refunded");
    assert_eq!(attempts[0].1, 400);
    worker(&db).await;
    refund_totals(&db, &f, 1, 400).await;
}

// ---- H16: unpaid orders count towards the customer's own limit. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h16_an_unpaid_order_uses_up_the_customers_limit_until_it_is_given_up() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let code = unique_code("ONCE");
    let coupon = audience_coupon(&db, &code, false, None).await;
    limit_coupon(&db, coupon, None, Some(1)).await;
    let (mut payload, variant) = coupon_checkout(&db, &code).await;
    let user = payload.user_id;

    let first = held_order_for(&db, payload.clone(), variant).await.order;
    assert_eq!(discount_of(&db, first).await, 100);
    assert!(!offered(&db, user, &code).await);
    let reason = apply_reason(&db, user, &code).await;
    assert!(reason.contains("waiting for payment"), "{reason}");
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let second = checkout(&db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert!(second.message().contains("waiting for payment"), "{second}");

    // Somebody else is not affected by this customer's unpaid order.
    let (other, _) = coupon_checkout(&db, &code).await;
    assert_eq!(apply_reason(&db, other.user_id, &code).await, "OK");

    cancel(&db, first, Some(user)).await.unwrap();
    assert_eq!(apply_reason(&db, user, &code).await, "OK");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h16_a_paid_use_is_counted_once_and_the_reason_says_so() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let code = unique_code("TWICE");
    let coupon = audience_coupon(&db, &code, false, None).await;
    limit_coupon(&db, coupon, None, Some(2)).await;
    let (mut payload, variant) = coupon_checkout(&db, &code).await;
    let user = payload.user_id;

    let first = held_order_for(&db, payload.clone(), variant).await.order;
    pay(&db, first).await;
    assert_eq!(
        apply_reason(&db, user, &code).await,
        "OK",
        "one use is left"
    );
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let second = held_order_for(&db, payload, variant).await.order;
    pay(&db, second).await;
    assert_eq!(
        apply_reason(&db, user, &code).await,
        "You have already used this coupon"
    );
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h16_two_checkouts_at_once_get_one_discount() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let code = unique_code("BOTH");
    let coupon = audience_coupon(&db, &code, false, None).await;
    limit_coupon(&db, coupon, None, Some(1)).await;
    let (one, _) = coupon_checkout(&db, &code).await;
    let txn = db.begin().await.unwrap();
    let other = seed_variant(&txn, &uuid::Uuid::new_v4().simple().to_string(), 1000, 5).await;
    txn.commit().await.unwrap();
    let mut two = one.clone();
    two.selected_cart_ids = vec![add_to_bag(&db, one.user_id, other, 1).await];
    let keys = [uuid::Uuid::new_v4(), uuid::Uuid::new_v4()].map(|k| k.to_string());
    let (a, b) = tokio::join!(checkout(&db, one, &keys[0]), checkout(&db, two, &keys[1]));
    let mut total = 0;
    for order in [a, b].into_iter().flatten() {
        total += discount_of(&db, order).await;
    }
    assert_eq!(total, 100, "exactly one order may get the discount");
}

// ---- H17: one exchange creates one replacement order. ----

struct Exchange {
    id: i64,
    user: i64,
    returned: i64,
    wanted: i64,
}

/// A paid order whose item is approved for a swap; `wanted_stock` pieces of the new size are left.
async fn approved_exchange(db: &DatabaseConnection, wanted_stock: i64) -> Exchange {
    let hold = held_order(db).await;
    pay(db, hold.order).await;
    let txn = db.begin().await.unwrap();
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let wanted = seed_variant(&txn, &tag, 1000, wanted_stock).await;
    txn.commit().await.unwrap();
    run_sql(
        db,
        "INSERT INTO ExchangeRequests (order_id, user_id, order_detail_id, desired_variant_id, quantity, status, reason) \
         SELECT OrderID, ?, OrderDetailID, ?, 1, 'approved', 'size' FROM OrderDetails WHERE OrderID = ?",
        vec![hold.user.into(), wanted.into(), hold.order.into()],
    )
    .await;
    let id = count(
        db,
        "SELECT exchange_id AS n FROM ExchangeRequests WHERE order_id = ?",
        hold.order,
    )
    .await;
    Exchange {
        id,
        user: hold.user,
        returned: hold.variant,
        wanted,
    }
}

async fn mark_received(
    db: &DatabaseConnection,
    exchange: &Exchange,
) -> Result<proto::proto::core::ExchangeRequestResponse, tonic::Status> {
    let request = proto::proto::core::AdminMarkExchangeReceivedRequest {
        exchange_id: exchange.id,
    };
    core_operations::handlers::exchanges::admin_mark_exchange_received(db, Request::new(request))
        .await
        .map(|r| r.into_inner().items.remove(0))
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h17_marking_received_twice_at_once_creates_one_replacement() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let exchange = approved_exchange(&db, 5).await;
    let returned_before = stock(&db, exchange.returned).await;

    let (a, b) = tokio::join!(mark_received(&db, &exchange), mark_received(&db, &exchange));
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_eq!(order_count(&db, exchange.user).await, 2, "one replacement");
    assert_eq!(stock(&db, exchange.wanted).await, 4, "one piece is taken");
    assert_eq!(
        stock(&db, exchange.returned).await,
        returned_before + 1,
        "the returned piece is put back once"
    );
    assert!(a.replacement_order_id.is_some());
    assert_eq!(a.replacement_order_id, b.replacement_order_id);

    // A later retry, for example after a timeout, changes nothing.
    let again = mark_received(&db, &exchange).await.unwrap();
    assert_eq!(again.replacement_order_id, a.replacement_order_id);
    assert_eq!(order_count(&db, exchange.user).await, 2);
}

/// The returned piece stays in stock, and the replacement is made once there is one to send.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h17_a_sold_out_replacement_can_be_retried_without_leftovers() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let exchange = approved_exchange(&db, 0).await;
    let returned_before = stock(&db, exchange.returned).await;

    let err = mark_received(&db, &exchange).await.unwrap_err();
    assert_eq!(err.code(), tonic::Code::FailedPrecondition, "{err}");
    assert_eq!(order_count(&db, exchange.user).await, 1);
    assert_eq!(stock(&db, exchange.returned).await, returned_before + 1);

    run_sql(
        &db,
        "UPDATE Inventory SET QuantityAvailable = 1 WHERE VariantID = ?",
        vec![exchange.wanted.into()],
    )
    .await;
    let done = mark_received(&db, &exchange).await.unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(order_count(&db, exchange.user).await, 2);
    assert_eq!(stock(&db, exchange.wanted).await, 0);
    assert_eq!(stock(&db, exchange.returned).await, returned_before + 1);
}

/// R32: the customer bought the pieces before, so a limit set since then must not stop the swap.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_an_exchange_is_never_stopped_by_the_order_limit() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let exchange = approved_exchange(&db, 5).await;
    for (sql, id) in [
        (
            "UPDATE ExchangeRequests SET quantity = 2 WHERE exchange_id = ?",
            exchange.id,
        ),
        (
            "UPDATE OrderDetails SET Quantity = 2 WHERE OrderDetailID = \
             (SELECT order_detail_id FROM ExchangeRequests WHERE exchange_id = ?)",
            exchange.id,
        ),
        (
            "UPDATE Products SET max_per_order = 1 WHERE ProductID = \
             (SELECT ProductID FROM ProductVariants WHERE VariantID = ?)",
            exchange.wanted,
        ),
    ] {
        run_sql(&db, sql, vec![id.into()]).await;
    }
    let done = mark_received(&db, &exchange).await.unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(stock(&db, exchange.wanted).await, 3);
}

// ---- H10: saving a product must not undo a sale. ----

/// The admin form saves every size with the number it showed when the page was opened.
async fn save_stock(
    db: &DatabaseConnection,
    variant: i64,
    quantity: i64,
    seen: Option<i64>,
) -> Result<i64, tonic::Status> {
    let inventory_id = count(
        db,
        "SELECT InventoryID AS n FROM Inventory WHERE VariantID = ?",
        variant,
    )
    .await;
    let txn = db.begin().await.unwrap();
    let saved = core_operations::handlers::inventory::update_inventory_item(
        &txn,
        Request::new(proto::proto::core::UpdateInventoryItemRequest {
            inventory_id,
            variant_id: Some(variant),
            quantity_available: Some(quantity),
            reorder_level: Some(2),
            expected_quantity_available: seen,
        }),
    )
    .await?
    .into_inner()
    .items
    .remove(0);
    txn.commit().await.unwrap();
    assert_eq!(saved.reorder_level, 2, "the other fields are still saved");
    Ok(saved.quantity_available)
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h10_saving_an_unchanged_stock_number_does_not_undo_a_sale() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await; // Five in stock when the form was opened; one is sold.
    assert_eq!(stock(&db, hold.variant).await, 4);
    assert_eq!(save_stock(&db, hold.variant, 5, Some(5)).await.unwrap(), 4);
    assert_eq!(stock(&db, hold.variant).await, 4);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h10_a_new_stock_number_is_refused_if_something_sold_meanwhile() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    let err = save_stock(&db, hold.variant, 10, Some(5))
        .await
        .unwrap_err();
    assert_eq!(err.code(), tonic::Code::FailedPrecondition);
    assert!(err.message().contains("changed from 5 to 4"), "{err}");
    assert_eq!(stock(&db, hold.variant).await, 4);

    // After a reload the same change goes through.
    assert_eq!(save_stock(&db, hold.variant, 9, Some(4)).await.unwrap(), 9);
}

// ---- M36, M37, R10, R11: exchanges. ----

async fn set_exchange(
    db: &DatabaseConnection,
    exchange: i64,
    status: &str,
) -> Result<String, tonic::Status> {
    let txn = db.begin().await.unwrap();
    let request = proto::proto::core::AdminUpdateExchangeStatusRequest {
        exchange_id: exchange,
        status: status.into(),
        note: None,
    };
    let saved = core_operations::handlers::exchanges::admin_update_exchange_status(
        &txn,
        Request::new(request),
    )
    .await?;
    txn.commit().await.unwrap();
    Ok(saved.into_inner().items.remove(0).status)
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m36_a_received_exchange_cannot_go_back_and_restock_again() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let exchange = approved_exchange(&db, 0).await;
    let before = stock(&db, exchange.returned).await;
    // The new size is sold out, so the exchange stays at "received".
    assert!(mark_received(&db, &exchange).await.is_err());
    assert_eq!(stock(&db, exchange.returned).await, before + 1);

    for target in [
        "requested",
        "approved",
        "in_transit",
        "rejected",
        "cancelled",
    ] {
        let refused = set_exchange(&db, exchange.id, target).await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{target}");
    }

    // One that was moved back before this rule existed.
    run_sql(
        &db,
        "UPDATE ExchangeRequests SET status = 'approved' WHERE exchange_id = ?",
        vec![exchange.id.into()],
    )
    .await;
    assert!(mark_received(&db, &exchange).await.is_err());
    assert_eq!(stock(&db, exchange.returned).await, before + 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m36_an_open_exchange_only_moves_forward() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for (steps, refused) in [
        (
            vec!["approved", "in_transit"],
            vec!["requested", "approved"],
        ),
        (
            vec!["in_transit", "cancelled"],
            vec!["approved", "rejected"],
        ),
        (
            vec!["rejected"],
            vec!["requested", "approved", "in_transit"],
        ),
    ] {
        let exchange = approved_exchange(&db, 1).await;
        run_sql(
            &db,
            "UPDATE ExchangeRequests SET status = 'requested' WHERE exchange_id = ?",
            vec![exchange.id.into()],
        )
        .await;
        for step in &steps {
            assert_eq!(&set_exchange(&db, exchange.id, step).await.unwrap(), step);
        }
        for target in refused {
            let error = set_exchange(&db, exchange.id, target).await.unwrap_err();
            assert_eq!(
                error.code(),
                tonic::Code::FailedPrecondition,
                "{steps:?} then {target}"
            );
        }
    }
}

async fn schedule_pickup(
    db: &DatabaseConnection,
    exchange: i64,
) -> Result<proto::proto::core::ExchangeRequestResponse, tonic::Status> {
    let request = proto::proto::core::ScheduleExchangePickupRequest {
        exchange_id: exchange,
    };
    core_operations::handlers::exchanges::schedule_exchange_pickup(db, Request::new(request))
        .await
        .map(|r| r.into_inner().items.remove(0))
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m37_a_double_click_books_one_exchange_pickup() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let exchange = approved_exchange(&db, 1).await;

    let (a, b) = tokio::join!(
        schedule_pickup(&db, exchange.id),
        schedule_pickup(&db, exchange.id)
    );
    let results = [a, b];
    let booked: Vec<_> = results.iter().flatten().collect();
    assert_eq!(booked.len(), 1);
    for refused in results.iter().filter_map(|r| r.as_ref().err()) {
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{refused}");
    }
    assert_eq!(provider.state.lock().unwrap().return_pickups.len(), 1);

    // Later clicks show the pickup that was booked.
    let again = schedule_pickup(&db, exchange.id).await.unwrap();
    assert!(again.pickup_awb_code.is_some());
    assert_eq!(again.pickup_awb_code, booked[0].pickup_awb_code);
    assert_eq!(provider.state.lock().unwrap().return_pickups.len(), 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m37_a_refused_or_interrupted_exchange_pickup_can_be_booked_again() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let exchange = approved_exchange(&db, 1).await;

    provider.state.lock().unwrap().refuse_return_pickups = true;
    assert!(schedule_pickup(&db, exchange.id).await.is_err());
    provider.state.lock().unwrap().refuse_return_pickups = false;
    assert!(schedule_pickup(&db, exchange.id).await.is_ok());

    // The service stopped while it was booking: refused at first, possible again later.
    let exchange = approved_exchange(&db, 1).await;
    for (minutes, allowed) in [(1, false), (30, true)] {
        run_sql(
            &db,
            "UPDATE ExchangeRequests SET pickup_status = 'Booking pickup', \
             pickup_scheduled_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE) WHERE exchange_id = ?",
            vec![minutes.into(), exchange.id.into()],
        )
        .await;
        let result = schedule_pickup(&db, exchange.id).await;
        assert_eq!(result.is_ok(), allowed, "{minutes} minutes: {result:?}");
    }
}

/// The replacement order of a finished exchange.
async fn replacement(db: &DatabaseConnection) -> (Exchange, i64) {
    let exchange = approved_exchange(db, 3).await;
    let done = mark_received(db, &exchange).await.unwrap();
    let order = done.replacement_order_id.unwrap();
    (exchange, order)
}

async fn replacement_alerts(db: &DatabaseConnection, order: i64) -> i64 {
    count(
        db,
        "SELECT COUNT(*) AS n FROM OutboxEvents WHERE aggregate_id = ? \
         AND event_type = 'AdminOrderEmail' \
         AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.kind')) = 'shipment_problem' \
         AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.advice')) LIKE '%exchange%'",
        order,
    )
    .await
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r10_an_admin_hears_about_a_replacement_that_came_back() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (exchange, order) = replacement(&db).await;
    let awb = format!("AWB{}", uuid::Uuid::new_v4().simple());
    run_sql(
        &db,
        "INSERT INTO Shipments (order_id, awb_code, shiprocket_order_id, shiprocket_status_id, \
         shipment_status, logistics_status, can_customer_cancel) \
         VALUES (?, ?, ?, 1, 'awb_assigned', 'booked', 0)",
        vec![order.into(), awb.clone().into(), format!("7{order}").into()],
    )
    .await;
    let back = json!({"awb": awb, "shipment_status_id": 10, "shipment_status": "RTO DELIVERED",
                      "current_status": "RTO DELIVERED", "is_return": 0, "scans": null});
    for _ in 0..2 {
        let request = IngestWebhookRequest {
            provider: "shiprocket".into(),
            event_type: "shiprocket.update".into(),
            webhook_id: uuid::Uuid::new_v4().to_string(),
            payload_json: back.to_string(),
            signature_verified: true,
            provider_event_id: None,
            raw_signature: Some(WEBHOOK_SECRET.into()),
        };
        assert_event_processed(ingest(&db, request).await.unwrap());
    }
    assert_eq!(order_status(&db, order).await, "cancelled");
    assert_eq!(stock(&db, exchange.wanted).await, 3, "restocked once");
    assert_eq!(replacement_alerts(&db, order).await, 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r10_an_admin_hears_about_a_cancelled_replacement_but_not_about_other_orders() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (exchange, order) = replacement(&db).await;
    cancel(&db, order, Some(exchange.user)).await.unwrap();
    assert_eq!(replacement_alerts(&db, order).await, 1);

    let normal = held_order(&db).await;
    cancel(&db, normal.order, Some(normal.user)).await.unwrap();
    assert_eq!(replacement_alerts(&db, normal.order).await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r11_a_replacement_stays_free_when_it_is_booked() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (_, order) = replacement(&db).await;
    run_sql(
        &db,
        "UPDATE Orders SET earliest_booking_at = '2020-01-01' WHERE OrderID = ?",
        vec![order.into()],
    )
    .await;
    core_operations::handlers::shipments::book_order_after_validation(
        &db,
        order,
        Utc::now(),
        "regression_r11",
    )
    .await
    .unwrap();
    // Leave nothing for a later booking-worker test to pick up.
    run_sql(
        &db,
        "UPDATE Shipments SET logistics_status = 'cancelled' WHERE order_id = ?",
        vec![order.into()],
    )
    .await;
    let saved = orders::Entity::find_by_id(order)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.grand_total_minor, 0);
    assert_eq!(saved.shipping_charge_minor.unwrap_or(0), 0);
    assert_eq!(
        saved.payment_method.as_deref(),
        Some("prepaid"),
        "the courier must not collect cash"
    );
}
