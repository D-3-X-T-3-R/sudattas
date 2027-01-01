//! Database-backed proofs for the admin status dropdown and payments under review.
use super::*;
use core_operations::order_state_machine::{transition_order_status, OrderState};
use proto::proto::core::UpdateOrderRequest;

async fn order_row(db: &DatabaseConnection, order: i64) -> orders::Model {
    orders::Entity::find_by_id(order)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

/// What the admin page sends when a status is picked in the dropdown.
async fn pick_status(db: &DatabaseConnection, order: i64, name: &str) -> Result<(), tonic::Status> {
    let txn = db.begin().await.unwrap();
    let status_id = ensure_order_status_row(&txn, name).await.status_id;
    let row = order_row(db, order).await;
    let result = core_operations::handlers::orders::update_order(
        &txn,
        Request::new(UpdateOrderRequest {
            order_id: order,
            user_id: row.user_id,
            shipping_address_id: row.shipping_address_id,
            total_amount_paise: row.grand_total_minor,
            status_id,
        }),
    )
    .await;
    match result {
        Ok(_) => {
            txn.commit().await.unwrap();
            Ok(())
        }
        Err(err) => {
            txn.rollback().await.unwrap();
            Err(err)
        }
    }
}

// ---- R2: the status dropdown only changes labels, so it must refuse anything that moves money. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r2_the_dropdown_cannot_damage_an_unpaid_online_order() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    assert_eq!(order_status(&db, hold.order).await, "active_sale");
    for picked in ["cancelled", "partially_cancelled", "confirmed"] {
        let refused = pick_status(&db, hold.order, picked)
            .await
            .expect_err(picked);
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{picked}");
        assert_eq!(order_status(&db, hold.order).await, "active_sale");
    }
    // The customer can still pay, and the sale is recorded in full.
    let f = as_payment_fixture(&hold, 0);
    ingest(
        &db,
        webhook_request(capture_body(&f), &format!("r2_{}", hold.order)),
    )
    .await
    .unwrap();
    assert_paid_once(&db, &f).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r2_the_dropdown_cannot_call_a_paid_order_refunded_or_cancelled() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = paid_fixture(&db).await;
    for picked in [
        "refunded",
        "cancelled",
        "partially_cancelled",
        "cancel_pending_logistics",
    ] {
        let refused = pick_status(&db, f.order, picked).await.expect_err(picked);
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{picked}");
        assert_eq!(order_status(&db, f.order).await, "confirmed");
    }
    pick_status(&db, f.order, "processing").await.unwrap();
    assert_eq!(order_status(&db, f.order).await, "processing");
}

/// An unpaid order with one item cancelled must not reach packing either.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r2_a_partly_cancelled_unpaid_order_cannot_be_moved_to_packing() {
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
            acting_user_id: None,
        }),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    for picked in ["confirmed", "processing", "shipped", "delivered"] {
        let refused = pick_status(&db, f.order, picked).await.expect_err(picked);
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{picked}");
    }
}

/// The request still carries a customer, address and total. Only the status may change.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r2_changing_the_status_changes_nothing_else() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = paid_fixture(&db).await;
    let other = payment_fixture(&db).await;
    let before = order_row(&db, f.order).await;
    let elsewhere = order_row(&db, other.order).await;
    let txn = db.begin().await.unwrap();
    let status_id = ensure_order_status_row(&txn, "processing").await.status_id;
    core_operations::handlers::orders::update_order(
        &txn,
        Request::new(UpdateOrderRequest {
            order_id: f.order,
            user_id: elsewhere.user_id,
            shipping_address_id: elsewhere.shipping_address_id,
            total_amount_paise: 1,
            status_id,
        }),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    let after = order_row(&db, f.order).await;
    assert_eq!(after.status_id, status_id);
    assert_eq!(after.user_id, before.user_id);
    assert_eq!(after.shipping_address_id, before.shipping_address_id);
    assert_eq!(after.total_amount, before.total_amount);
}

/// Older orders may already have been confirmed by hand. Their payment must still be recorded.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r2_a_payment_is_recorded_even_if_the_order_already_says_confirmed() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    let txn = db.begin().await.unwrap();
    for status in [None, Some(PaymentStatus::Captured)] {
        transition_order_status(
            &txn,
            f.order,
            OrderState::Paid,
            "regression",
            "system",
            None,
            status,
        )
        .await
        .unwrap();
    }
    txn.commit().await.unwrap();
    assert_eq!(
        order_row(&db, f.order).await.payment_status,
        Some(PaymentStatus::Captured)
    );
}

// ---- R3: a flagged payment has a way out, and "refunded" is only said when it is true. ----

async fn resolve(
    db: &DatabaseConnection,
    order: i64,
    resolution: &str,
) -> Result<String, tonic::Status> {
    let txn = db.begin().await.unwrap();
    let result = core_operations::handlers::orders::resolve_needs_review(
        &txn,
        Request::new(proto::proto::core::ResolveNeedsReviewRequest {
            order_id: order,
            resolution: resolution.into(),
            actor_id: "1".into(),
        }),
    )
    .await;
    match result {
        Ok(response) => {
            txn.commit().await.unwrap();
            Ok(response.into_inner().message)
        }
        Err(err) => {
            txn.rollback().await.unwrap();
            Err(err)
        }
    }
}

async fn capture_of(db: &DatabaseConnection, f: &PaymentFixture, amount: i64, currency: &str) {
    let mut body = capture_body(f);
    body["payload"]["payment"]["entity"]["amount"] = json!(amount);
    body["payload"]["payment"]["entity"]["currency"] = json!(currency);
    let key = format!("odd_{}", uuid::Uuid::new_v4().simple());
    assert_event_processed(ingest(db, webhook_request(body, &key)).await.unwrap());
}

async fn refund_emails(db: &DatabaseConnection, order: i64) -> u64 {
    outbox_events::Entity::find()
        .filter(outbox_events::Column::AggregateId.eq(order.to_string()))
        .filter(outbox_events::Column::EventType.eq("Refunded"))
        .count(db)
        .await
        .unwrap()
}

/// Razorpay holds a payment that is not what we asked for.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn r3_a_wrong_payment_goes_to_review_and_is_refunded_by_hand() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for (amount, currency) in [(900, "INR"), (1000, "USD")] {
        let hold = held_order(&db).await;
        let f = as_payment_fixture(&hold, 0);
        capture_of(&db, &f, amount, currency).await;
        assert_eq!(order_status(&db, hold.order).await, "needs_review");
        let intent = intent_of(&db, hold.order).await;
        assert_eq!(intent.status, PaymentIntentStatus::NeedsReview);
        assert_eq!(intent.razorpay_payment_id.as_ref(), Some(&f.payment));
        assert_unpaid(&db, &f).await;

        resolve(&db, hold.order, "refunded").await.unwrap();
        assert_eq!(
            order_status(&db, hold.order).await,
            "cancelled",
            "Razorpay still has the money"
        );
        assert_eq!(refund_emails(&db, hold.order).await, 0);
        assert_eq!(stock(&db, hold.variant).await, 5);
        worker(&db).await;
        assert!(
            provider.state.lock().unwrap().refunds.is_empty(),
            "the right amount is not known for certain, so nothing is sent"
        );
        let attempts = money_and_stock::attempts_of(&db, hold.order).await;
        assert_eq!(attempts.len(), 1);
        let waiting = attempt(&db, attempts[0].0).await;
        assert_eq!(waiting.status, "needs_review");
        let reason = waiting.provider_error.unwrap();
        for part in [
            f.payment.as_str(),
            &format!("{}.00 {currency}", amount / 100),
        ] {
            assert!(reason.contains(part), "{part} missing from: {reason}");
        }

        money_and_stock::resolve_attempt(&db, attempts[0].0, "mark_settled")
            .await
            .unwrap();
        assert_eq!(order_status(&db, hold.order).await, "refunded");
    }
}

/// An admin moved an order to review, and then the right payment arrived.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn r3_a_good_payment_under_review_can_be_accepted_or_refunded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for how in ["paid", "refunded", "cancelled", "customer"] {
        let hold = held_order(&db).await;
        let f = as_payment_fixture(&hold, 0);
        pick_status(&db, hold.order, "needs_review").await.unwrap();
        capture_of(&db, &f, 1000, "INR").await;
        assert_eq!(order_status(&db, hold.order).await, "needs_review");
        let refused = pick_status(&db, hold.order, "pending").await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition);

        provider.state.lock().unwrap().refunds.clear();
        if how == "customer" {
            cancel(&db, hold.order, Some(hold.user)).await.unwrap();
        } else {
            resolve(&db, hold.order, how).await.unwrap();
        }
        worker(&db).await;
        if how == "paid" {
            assert_eq!(order_status(&db, hold.order).await, "confirmed");
            assert_paid_once(&db, &f).await;
            capture_of(&db, &f, 1000, "INR").await;
            assert_paid_once(&db, &f).await;
            assert_eq!(stock(&db, hold.variant).await, 4);
            // A later cancellation knows which payment to return.
            cancel(&db, hold.order, None).await.unwrap();
            worker(&db).await;
        }
        refund_totals(&db, &f, 1, 1000).await;
        // Other tests may leave a refund of their own in the queue.
        let sent = provider.state.lock().unwrap().refunds.clone();
        let ours = format!("refund_{}_", hold.order);
        assert_eq!(
            sent.iter().filter(|key| key.starts_with(&ours)).count(),
            1,
            "{how}"
        );
        assert_eq!(order_status(&db, hold.order).await, "refunded", "{how}");
        assert_eq!(stock(&db, hold.variant).await, 5, "{how}");
    }
}

/// The browser says it paid but Razorpay has not confirmed it, so there may be money to return.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn r3_an_unconfirmed_payment_is_not_called_refunded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    let f = as_payment_fixture(&hold, 0);
    callback(&db, &f).await.unwrap();
    pick_status(&db, hold.order, "needs_review").await.unwrap();
    let message = resolve(&db, hold.order, "refunded").await.unwrap();
    assert!(message.contains("not confirmed"), "{message}");
    assert_eq!(order_status(&db, hold.order).await, "cancelled");
    assert_eq!(refund_emails(&db, hold.order).await, 0);
    // Razorpay confirms it after all.
    capture_of(&db, &f, 1000, "INR").await;
    assert_late_payment_refunded(&db, &f).await;
}

/// The payment check gave up, or an earlier try failed, and then the right payment arrived.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r3_a_matching_payment_repairs_a_healthy_order() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for status in ["needs_review", "failed"] {
        let hold = held_order(&db).await;
        let f = as_payment_fixture(&hold, 0);
        callback(&db, &f).await.unwrap();
        run_sql(
            &db,
            "UPDATE PaymentIntents SET status = ? WHERE order_id = ?",
            vec![status.into(), hold.order.into()],
        )
        .await;
        capture_of(&db, &f, 1000, "INR").await;
        assert_paid_once(&db, &f).await;
        assert_eq!(order_status(&db, hold.order).await, "confirmed", "{status}");
    }
}

/// Two payments for one order: nobody can guess what to return, and neither may be forgotten.
#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn r3_every_payment_found_during_review_is_named() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let hold = held_order(&db).await;
    let first = as_payment_fixture(&hold, 0);
    let second = as_payment_fixture(&hold, 0);
    capture_of(&db, &first, 900, "INR").await;
    capture_of(&db, &second, 1000, "INR").await;
    resolve(&db, hold.order, "cancelled").await.unwrap();
    worker(&db).await;
    assert!(provider.state.lock().unwrap().refunds.is_empty());
    let attempts = money_and_stock::attempts_of(&db, hold.order).await;
    let reason = attempt(&db, attempts[0].0).await.provider_error.unwrap();
    assert!(reason.contains(&first.payment) && reason.contains(&second.payment));
}

/// Cancelling one item would take the order out of review with its payment still unresolved.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r3_one_item_cannot_be_cancelled_while_the_payment_is_under_review() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    let (first, _) = critical_fixes::split_into_two_lines(&db, f.order).await;
    capture_of(&db, &f, 900, "INR").await;
    let txn = db.begin().await.unwrap();
    let refused = core_operations::handlers::orders::cancel_order_items(
        &txn,
        Request::new(proto::proto::core::CancelOrderItemsRequest {
            order_id: f.order,
            order_detail_ids: vec![first],
            acting_user_id: None,
        }),
    )
    .await
    .unwrap_err();
    txn.rollback().await.unwrap();
    assert_eq!(refused.code(), tonic::Code::FailedPrecondition);
}

// ---- M27: a payment that never gets confirmed does not hold its stock for good. ----

/// The background payment check, run until it gives up.
async fn exhaust_payment_checks(db: &DatabaseConnection, order: i64) {
    for _ in 0..12 {
        core_operations::procedures::commerce_reconciliation::process(db)
            .await
            .unwrap();
        run_sql(
            db,
            "UPDATE PaymentReconciliationV2 SET next_attempt_at = UTC_TIMESTAMP(6) WHERE intent_id = (SELECT intent_id FROM PaymentIntents WHERE order_id = ?)",
            vec![order.into()],
        )
        .await;
    }
    assert_eq!(
        intent_of(db, order).await.status,
        PaymentIntentStatus::NeedsReview
    );
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m27_stock_is_released_when_a_signed_payment_never_succeeded() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    provider.state.lock().unwrap().payment_status = "failed".into();
    for gave_up in [false, true] {
        let hold = held_order(&db).await;
        callback(&db, &as_payment_fixture(&hold, 0)).await.unwrap();
        if gave_up {
            exhaust_payment_checks(&db, hold.order).await;
        }
        assert_eq!(stock(&db, hold.variant).await, 4);
        hold_ended(&db, hold.order, 1).await;
        run_expiry(&db).await;
        assert_eq!(order_status(&db, hold.order).await, "cancelled");
        assert_eq!(stock(&db, hold.variant).await, 5, "gave up: {gave_up}");
        assert_eq!(
            intent_of(&db, hold.order).await.status,
            PaymentIntentStatus::Failed
        );
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m27_an_uncertain_signed_payment_holds_stock_for_a_day_at_most() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for outage in [false, true] {
        let hold = held_order(&db).await;
        callback(&db, &as_payment_fixture(&hold, 0)).await.unwrap();
        let authorized = provider_payment(&hold, "authorized");
        {
            let mut state = provider.state.lock().unwrap();
            state.order_lookup_down = outage;
            state.order_payments.push(authorized);
        }
        for (minutes, left) in [(1, 4), (61, 4), (24 * 60 + 1, 5)] {
            hold_ended(&db, hold.order, minutes).await;
            run_expiry(&db).await;
            assert_eq!(
                stock(&db, hold.variant).await,
                left,
                "outage: {outage}, {minutes} minutes"
            );
        }
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m27_a_good_payment_still_confirms_the_order_after_the_checks_gave_up() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    provider.state.lock().unwrap().payment_status = "authorized".into();
    let hold = held_order(&db).await;
    let f = as_payment_fixture(&hold, 0);
    callback(&db, &f).await.unwrap();
    exhaust_payment_checks(&db, hold.order).await;
    let mut captured = provider_payment(&hold, "captured");
    captured["id"] = json!(f.payment);
    provider.state.lock().unwrap().order_payments.push(captured);
    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    assert_paid_once(&db, &f).await;
    assert_eq!(order_status(&db, hold.order).await, "confirmed");
    assert_eq!(stock(&db, hold.variant).await, 4);
}

/// Razorpay said "unpaid", and the customer finished paying before we acted on that answer.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m27_a_payment_signed_during_the_check_is_not_released() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let hold = held_order(&db).await;
    hold_ended(&db, hold.order, 1).await;
    provider.state.lock().unwrap().order_lookup_delay_ms = 2000;
    let f = as_payment_fixture(&hold, 0);
    tokio::join!(run_expiry(&db), async {
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        callback(&db, &f).await.unwrap();
    });
    assert_eq!(order_status(&db, hold.order).await, "active_sale");
    assert_eq!(stock(&db, hold.variant).await, 4);
}
