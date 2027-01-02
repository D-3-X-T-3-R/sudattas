//! Database-backed proofs for the saved address, late payment, checkout and exchange fixes.
use super::*;
use core_db_entities::entity::shipping_addresses;
use core_operations::handlers::shipping_address::{
    delete_shipping_address, get_shipping_address, update_shipping_address,
};
use proto::proto::core::{
    DeleteShippingAddressRequest, GetShippingAddressRequest, PlaceOrderAdminLineItem,
    PlaceOrderAdminRequest, ShippingAddressResponse, UpdateShippingAddressRequest,
};

async fn address_row(db: &DatabaseConnection, id: i64) -> shipping_addresses::Model {
    shipping_addresses::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

/// The form as the customer's page sends it: every field, whether it changed or not.
fn address_form(a: &shipping_addresses::Model) -> UpdateShippingAddressRequest {
    UpdateShippingAddressRequest {
        shipping_address_id: a.shipping_address_id,
        user_id: a.user_id,
        is_default: a.is_default == 1,
        country: a.country.clone(),
        state_region: a.state_region.clone(),
        city: a.city.clone(),
        postal_code: a.postal_code.clone(),
        road: a.road.clone(),
        apartment_no_or_name: a.apartment_no_or_name.clone(),
        recipient_name: a.recipient_name.clone(),
        phone_number: a.phone_number.clone(),
    }
}

async fn edit_address(
    db: &DatabaseConnection,
    form: UpdateShippingAddressRequest,
) -> Result<ShippingAddressResponse, tonic::Status> {
    let txn = db.begin().await.unwrap();
    let saved = update_shipping_address(&txn, Request::new(form)).await?;
    txn.commit().await.unwrap();
    Ok(saved.into_inner().items.remove(0))
}

/// What the customer's address pages list.
async fn listed_addresses(db: &DatabaseConnection, user: i64) -> Vec<ShippingAddressResponse> {
    let txn = db.begin().await.unwrap();
    let all = get_shipping_address(&txn, Request::new(GetShippingAddressRequest {})).await;
    let mut all = all.unwrap().into_inner().items;
    all.retain(|a| a.user_id == Some(user));
    all
}

// ---- H9: editing a saved address leaves existing orders alone. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h9_editing_an_address_does_not_redirect_an_existing_order() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    let (payload, variant) = checkout_fixture(&db).await;
    let (user, first) = (payload.user_id, payload.shipping_address_id);
    let order = checkout(&db, payload.clone(), &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let before = address_row(&db, first).await;

    let mut form = address_form(&before);
    form.city = "Delhi".into();
    form.postal_code = "110001".into();
    let edited = edit_address(&db, form).await.unwrap();

    let order = orders::Entity::find_by_id(order).one(&db).await.unwrap();
    let goes_to = address_row(&db, order.unwrap().shipping_address_id).await;
    assert_eq!(
        (goes_to.city, goes_to.postal_code),
        (before.city.clone(), before.postal_code.clone()),
        "booking, emails and invoices read this row"
    );

    // The customer sees one address, the edited one, and it is still their default.
    let listed = listed_addresses(&db, user).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0], edited);
    assert_eq!(listed[0].postal_code, "110001");
    assert!(listed[0].is_default);

    // The next order goes to the edited address.
    let mut next = payload;
    next.shipping_address_id = edited.shipping_address_id;
    next.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let next = checkout(&db, next, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let next = orders::Entity::find_by_id(next).one(&db).await.unwrap();
    let goes_to = address_row(&db, next.unwrap().shipping_address_id).await;
    assert_eq!(goes_to.city, "Delhi");
}

/// The bag makes an address the default as soon as it is picked, and keeps using its id.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h9_choosing_a_default_address_keeps_its_id() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (payload, _) = checkout_fixture(&db).await;
    let address = address_row(&db, payload.shipping_address_id).await;
    let mut form = address_form(&address);
    form.is_default = true;
    form.road = Some(format!(" {} ", form.road.unwrap_or_default()));
    form.apartment_no_or_name = form.apartment_no_or_name.or(Some(String::new()));
    let saved = edit_address(&db, form).await.unwrap();
    assert_eq!(saved.shipping_address_id, address.shipping_address_id);
    assert!(saved.is_default);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h9_two_edits_at_once_leave_one_address() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (payload, _) = checkout_fixture(&db).await;
    let address = address_row(&db, payload.shipping_address_id).await;
    let form = |city: &str| UpdateShippingAddressRequest {
        city: city.into(),
        ..address_form(&address)
    };
    let (a, b) = tokio::join!(
        edit_address(&db, form("Delhi")),
        edit_address(&db, form("Mumbai"))
    );
    let refused = match (a, b) {
        (Ok(_), Err(e)) | (Err(e), Ok(_)) => e,
        other => panic!("one edit should win: {other:?}"),
    };
    assert_eq!(refused.code(), tonic::Code::NotFound, "{refused:?}");
    assert_eq!(listed_addresses(&db, payload.user_id).await.len(), 1);
}

// ---- L15: an address removed or replaced in another tab cannot be ordered to. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn l15_checkout_refuses_an_address_that_was_removed() {
    use core_operations::procedures::orders::estimate_checkout_shipping;
    use proto::proto::core::EstimateCheckoutShippingRequest;

    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    for edited in [false, true] {
        let (payload, variant) = checkout_fixture(&db).await;
        let address = address_row(&db, payload.shipping_address_id).await;
        if edited {
            let mut form = address_form(&address);
            form.city = "Delhi".into();
            edit_address(&db, form).await.unwrap();
        } else {
            let txn = db.begin().await.unwrap();
            let request = Request::new(DeleteShippingAddressRequest {
                shipping_address_id: address.shipping_address_id,
            });
            delete_shipping_address(&txn, request).await.unwrap();
            txn.commit().await.unwrap();
        }
        let refused = checkout(&db, payload.clone(), &uuid::Uuid::new_v4().to_string())
            .await
            .unwrap_err();
        assert!(refused.message().contains("address"), "{refused:?}");
        assert_eq!(order_count(&db, payload.user_id).await, 0);
        assert_eq!(stock(&db, variant).await, 5);

        let quote = EstimateCheckoutShippingRequest {
            user_id: payload.user_id,
            shipping_address_id: payload.shipping_address_id,
            selected_cart_ids: payload.selected_cart_ids,
            coupon_code: None,
        };
        let refused = estimate_checkout_shipping(&db, Request::new(quote)).await;
        assert!(refused.is_err(), "the bag shows the same problem");
    }
}

// ---- R7: a payment that arrives late is refunded even if its webhook never does. ----

/// Runs the background payment check until it has asked Razorpay about this order.
async fn check_closed_order(db: &DatabaseConnection, order: i64) {
    run_sql(
        db,
        "UPDATE PaymentReconciliationV2 SET next_attempt_at = '2000-01-01' WHERE intent_id = (SELECT intent_id FROM PaymentIntents WHERE order_id = ?)",
        vec![order.into()],
    )
    .await;
    for _ in 0..40 {
        core_operations::procedures::commerce_reconciliation::process(db)
            .await
            .unwrap();
        if next_check_in_minutes(db, order)
            .await
            .is_some_and(|m| m > 0)
        {
            return;
        }
    }
    panic!("nobody asked Razorpay about order {order}");
}

async fn next_check_in_minutes(db: &DatabaseConnection, order: i64) -> Option<i64> {
    db.query_one_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        "SELECT TIMESTAMPDIFF(MINUTE, UTC_TIMESTAMP(6), r.next_attempt_at) AS n FROM PaymentReconciliationV2 r JOIN PaymentIntents p ON p.intent_id = r.intent_id WHERE p.order_id = ?",
        [order.into()],
    ))
    .await
    .unwrap()
    .map(|row| row.try_get("", "n").unwrap())
}

/// A cancelled order, and the payment that Razorpay captures for it afterwards.
async fn closed_order(db: &DatabaseConnection, how: &str) -> (Hold, PaymentFixture) {
    let hold = held_order(db).await;
    let f = as_payment_fixture(&hold, 0);
    if how == "customer cancelled" {
        cancel(db, hold.order, Some(hold.user)).await.unwrap();
    } else {
        hold_ended(db, hold.order, 1).await;
        run_expiry(db).await;
    }
    assert_eq!(order_status(db, hold.order).await, "cancelled");
    if how == "expired, browser first" {
        callback(db, &f).await.unwrap();
    }
    (hold, f)
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn r7_a_late_payment_is_refunded_without_its_webhook() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for how in ["expired", "expired, browser first", "customer cancelled"] {
        let (hold, f) = closed_order(&db, how).await;
        let mut captured = provider_payment(&hold, "captured");
        captured["id"] = json!(f.payment);
        {
            let mut state = provider.state.lock().unwrap();
            state.payment_order = hold.gateway.clone();
            state.order_payments.push(captured);
        }

        check_closed_order(&db, hold.order).await;
        let attempts = money_and_stock::attempts_of(&db, hold.order).await;
        assert_eq!(attempts.len(), 1, "{how}: one refund is queued");
        assert_eq!(attempts[0].1, 1000, "{how}");
        assert_late_payment_refunded(&db, &f).await;
        assert_eq!(stock(&db, hold.variant).await, 5, "{how}");
    }
    assert_eq!(provider.state.lock().unwrap().refunds.len(), 3);
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn r7_an_unpaid_closed_order_is_asked_about_less_and_less_then_left_alone() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let (hold, f) = closed_order(&db, "expired").await;
    let mut waits = Vec::new();
    for _ in 0..8 {
        check_closed_order(&db, hold.order).await;
        waits.push(next_check_in_minutes(&db, hold.order).await.unwrap());
    }
    assert!(waits.windows(2).all(|w| w[0] <= w[1]), "{waits:?}");
    assert!((10..=60).contains(&waits[0]), "{waits:?}");
    assert!((600..=720).contains(&waits[7]), "{waits:?}");
    assert_eq!(order_status(&db, hold.order).await, "cancelled");

    // An outage is not an answer: the payment is still found afterwards.
    let mut captured = provider_payment(&hold, "captured");
    captured["id"] = json!(f.payment);
    {
        let mut state = provider.state.lock().unwrap();
        state.order_payments.push(captured);
        state.order_lookup_down = true;
    }
    check_closed_order(&db, hold.order).await;
    assert!(next_check_in_minutes(&db, hold.order).await.unwrap() <= 15);
    assert!(money_and_stock::attempts_of(&db, hold.order)
        .await
        .is_empty());
    provider.state.lock().unwrap().order_lookup_down = false;

    // Razorpay returns an uncaptured payment by itself after a few days, so old orders are left.
    hold_ended(&db, hold.order, 8 * 24 * 60).await;
    run_sql(
        &db,
        "UPDATE PaymentReconciliationV2 SET next_attempt_at = '2000-01-01' WHERE intent_id = (SELECT intent_id FROM PaymentIntents WHERE order_id = ?)",
        vec![hold.order.into()],
    )
    .await;
    for _ in 0..3 {
        core_operations::procedures::commerce_reconciliation::process(&db)
            .await
            .unwrap();
    }
    assert!(next_check_in_minutes(&db, hold.order).await.unwrap() < 0);

    hold_ended(&db, hold.order, 6 * 24 * 60).await;
    check_closed_order(&db, hold.order).await;
    assert_late_payment_refunded(&db, &f).await;
}

/// The wrong amount cannot be refunded automatically. An admin is asked once, not every check.
#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn r7_a_late_payment_of_the_wrong_amount_goes_to_an_admin_once() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let (hold, _) = closed_order(&db, "expired").await;
    let mut captured = provider_payment(&hold, "captured");
    captured["amount"] = json!(900);
    provider.state.lock().unwrap().order_payments.push(captured);
    check_closed_order(&db, hold.order).await;
    for _ in 0..3 {
        run_sql(&db, "UPDATE PaymentReconciliationV2 SET next_attempt_at = '2000-01-01' WHERE intent_id = (SELECT intent_id FROM PaymentIntents WHERE order_id = ?)", vec![hold.order.into()]).await;
        core_operations::procedures::commerce_reconciliation::process(&db)
            .await
            .unwrap();
    }
    let asked = count(
        &db,
        "SELECT COUNT(*) AS n FROM OrderEvents WHERE order_id = ? AND event_type = 'capture_needs_reconciliation'",
        hold.order,
    )
    .await;
    assert_eq!(asked, 1);
    let attempts = money_and_stock::attempts_of(&db, hold.order).await;
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].2, "needs_review");
}

// ---- M38: a healthy refund is never sent to review because of how often it was checked. ----

/// Runs the refund job as if the next check were due.
async fn refund_check(db: &DatabaseConnection, id: i64) {
    checked_ago(db, id, 7 * 60).await;
    worker(db).await;
}

async fn checked_ago(db: &DatabaseConnection, id: i64, minutes: i64) {
    run_sql(
        db,
        "UPDATE RefundAttempts SET updated_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE) WHERE attempt_id = ?",
        vec![minutes.into(), id.into()],
    )
    .await;
}

/// A refund that Razorpay accepted and is still working on.
async fn pending_refund(db: &DatabaseConnection, p: &Provider) -> (PaymentFixture, i64) {
    let f = paid_fixture(db).await;
    let id = queue_refund(db, &f).await;
    p.state.lock().unwrap().refund_pending = true;
    worker(db).await;
    assert_eq!(attempt(db, id).await.status, "submitted");
    (f, id)
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn m38_only_failed_checks_in_a_row_send_a_refund_to_review() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id) = pending_refund(&db, &p).await;
    for _ in 0..7 {
        refund_check(&db, id).await;
    }
    for _ in 0..3 {
        p.state.lock().unwrap().refund_lookup_down = true;
        for _ in 0..4 {
            refund_check(&db, id).await;
        }
        assert_eq!(attempt(&db, id).await.status, "submitted", "a short outage");
        p.state.lock().unwrap().refund_lookup_down = false;
        refund_check(&db, id).await;
    }
    p.state.lock().unwrap().refund_lookup_down = true;
    for _ in 0..5 {
        refund_check(&db, id).await;
    }
    let stuck = attempt(&db, id).await;
    assert_eq!(stuck.status, "needs_review");

    // Retry asks again, and the refund finishes without a second request.
    {
        let mut state = p.state.lock().unwrap();
        state.refund_lookup_down = false;
        state.refund_pending = false;
    }
    money_and_stock::resolve_attempt(&db, id, "retry")
        .await
        .unwrap();
    worker(&db).await;
    refund_totals(&db, &f, 1, 1000).await;
    assert_eq!(p.state.lock().unwrap().refunds.len(), 1);
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn m38_an_old_pending_refund_is_checked_less_often() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id) = pending_refund(&db, &p).await;
    let lookups = |p: &Provider| p.state.lock().unwrap().refund_lookups;
    for (age_hours, due_after_minutes) in [(1, 6), (10, 60), (30 * 24, 360)] {
        run_sql(
            &db,
            "UPDATE RefundAttempts SET created_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? HOUR) WHERE attempt_id = ?",
            vec![age_hours.into(), id.into()],
        )
        .await;
        let before = lookups(&p);
        checked_ago(&db, id, due_after_minutes - 2).await;
        worker(&db).await;
        assert_eq!(lookups(&p), before, "{age_hours} h old: too early");
        checked_ago(&db, id, due_after_minutes + 2).await;
        worker(&db).await;
        assert_eq!(lookups(&p), before + 1, "{age_hours} h old: due");
    }
    p.state.lock().unwrap().refund_pending = false;
    refund_check(&db, id).await;
    refund_totals(&db, &f, 1, 1000).await;
}

// ---- R6: Mark settled settles the refund Razorpay already has, instead of adding another. ----

#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn r6_mark_settled_counts_an_accepted_refund_once() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    for row_saved in [true, false] {
        let f = paid_fixture(&db).await;
        let (first, second) = critical_fixes::split_into_two_lines(&db, f.order).await;
        critical_fixes::cancel_line_and_settle(&db, f.order, first).await;
        p.state.lock().unwrap().refund_pending = true;
        worker(&db).await;
        let id = money_and_stock::attempts_of(&db, f.order).await[0].0;
        let gateway = attempt(&db, id).await.gateway_refund_id.unwrap();
        run_sql(
            &db,
            "UPDATE RefundAttempts SET status = 'needs_review' WHERE attempt_id = ?",
            vec![id.into()],
        )
        .await;
        if !row_saved {
            run_sql(
                &db,
                "DELETE FROM Refunds WHERE order_id = ?",
                vec![f.order.into()],
            )
            .await;
        }

        money_and_stock::resolve_attempt(&db, id, "mark_settled")
            .await
            .unwrap();
        refund_totals(&db, &f, 1, 400).await;
        refund_event(&db, &f, &gateway, 400, "processed").await;
        refund_totals(&db, &f, 1, 400).await;

        p.state.lock().unwrap().refund_pending = false;
        critical_fixes::cancel_line_and_settle(&db, f.order, second).await;
        worker(&db).await;
        refund_totals(&db, &f, 2, 1000).await;
        assert_eq!(order_status(&db, f.order).await, "refunded");
    }
}

/// Razorpay says its refund failed, so the admin paid the customer another way.
#[tokio::test]
#[ignore = "exclusive isolated MySQL"]
async fn r6_mark_settled_after_a_failed_refund_records_the_admins_own() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (f, id) = pending_refund(&db, &p).await;
    let gateway = attempt(&db, id).await.gateway_refund_id.unwrap();
    refund_event(&db, &f, &gateway, 1000, "failed").await;
    assert_eq!(attempt(&db, id).await.status, "needs_review");
    money_and_stock::resolve_attempt(&db, id, "mark_settled")
        .await
        .unwrap();
    let settled = count(
        &db,
        "SELECT COUNT(*) AS n FROM Refunds WHERE order_id = ? AND status = 'processed' AND gateway_refund_id LIKE 'manual%'",
        f.order,
    )
    .await;
    assert_eq!(settled, 1);
    assert_eq!(order_status(&db, f.order).await, "refunded");
}

// ---- M34: an online payment is only ever created for an unpaid online order, for its real total. ----

async fn ask_to_pay(
    service: &core_operations::MyGRPCServices,
    order: i64,
    user: i64,
) -> Result<proto::proto::core::PaymentIntentResponse, tonic::Status> {
    use proto::proto::core::grpc_services_server::GrpcServices;
    service
        .create_payment_intent(Request::new(CreatePaymentIntentRequest {
            order_id: order,
            user_id: user,
            amount_paise: 1,
            currency: Some("USD".into()),
            razorpay_order_id: Some("order_chosen_by_the_caller".into()),
        }))
        .await
        .map(|r| r.into_inner().items.remove(0))
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m34_cash_closed_and_paid_orders_get_no_online_payment() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let service = shipping_status::webhook_service().await;

    let (mut payload, _) = checkout_fixture(&db).await;
    payload.payment_mode = Some("cod".into());
    let user = payload.user_id;
    let cash = checkout(&db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let (closed, _) = closed_order(&db, "customer cancelled").await;
    let paid = paid_fixture(&db).await;
    for (order, user) in [(closed.order, closed.user), (paid.order, paid.user)] {
        run_sql(
            &db,
            "DELETE FROM PaymentIntents WHERE order_id = ?",
            vec![order.into()],
        )
        .await;
        let refused = ask_to_pay(&service, order, user).await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{refused}");
    }
    let refused = ask_to_pay(&service, cash, user).await.unwrap_err();
    assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{refused}");
    let missing = ask_to_pay(&service, i64::MAX, user).await.unwrap_err();
    assert_eq!(missing.code(), tonic::Code::NotFound);
    assert_eq!(
        count(
            &db,
            "SELECT COUNT(*) AS n FROM PaymentIntents WHERE order_id = ?",
            cash
        )
        .await,
        0
    );
    // Only the checkout of the order that was later cancelled asked Razorpay for one.
    assert_eq!(p.state.lock().unwrap().orders.len(), 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m34_the_server_decides_what_is_paid() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let service = shipping_status::webhook_service().await;
    let f = payment_fixture(&db).await;
    run_sql(
        &db,
        "DELETE FROM PaymentIntents WHERE order_id = ?",
        vec![f.order.into()],
    )
    .await;

    let first = ask_to_pay(&service, f.order, f.user).await.unwrap();
    assert_eq!(first.amount_paise, 1000);
    assert_eq!(first.currency.as_deref(), Some("INR"));
    assert_eq!(first.user_id, Some(f.user));
    let created = p.state.lock().unwrap().orders.clone();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0], first.razorpay_order_id);

    // Asking again continues the same payment.
    let again = ask_to_pay(&service, f.order, f.user).await.unwrap();
    assert_eq!(again.intent_id, first.intent_id);
    assert_eq!(p.state.lock().unwrap().orders.len(), 1);

    // Nobody can start paying for an order as another customer.
    let stranger = ask_to_pay(&service, f.order, f.user + 1).await.unwrap_err();
    assert_eq!(stranger.code(), tonic::Code::PermissionDenied, "{stranger}");
}

// ---- R22, M29, M30: a clear refusal says why, and the same checkout can be tried again. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r22_a_coupon_that_stopped_working_is_refused_with_the_reason() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (mut payload, _) = checkout_fixture(&db).await;
    let code = format!("GONE{}", payload.user_id);
    let coupon = audience_coupon(&db, &code, false, None).await;
    payload.coupon_code = Some(code.clone());
    let key = uuid::Uuid::new_v4().to_string();

    let set = |sql: &'static str| run_sql(&db, sql, vec![coupon.into()]);
    for (broken, repaired, reason) in [
        (
            "UPDATE Coupons SET ends_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL 1 MINUTE) WHERE coupon_id = ?",
            "UPDATE Coupons SET ends_at = NULL WHERE coupon_id = ?",
            "expired",
        ),
        (
            "UPDATE Coupons SET min_delivered_orders = 2 WHERE coupon_id = ?",
            "UPDATE Coupons SET min_delivered_orders = NULL WHERE coupon_id = ?",
            "orders",
        ),
        (
            "INSERT INTO CouponScope (coupon_id, scope_type, scope_id, is_allowlist) VALUES (?, 'product', 2147483647, 1)",
            "DELETE FROM CouponScope WHERE coupon_id = ?",
            "cart",
        ),
    ] {
        set(broken).await;
        let refused = checkout(&db, payload.clone(), &key).await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{refused}");
        assert!(refused.message().contains(reason), "{refused}");
        assert!(refused.message().contains("Remove the coupon"), "{refused}");
        set(repaired).await;
    }
    assert_eq!(order_count(&db, payload.user_id).await, 0);
    assert!(p.state.lock().unwrap().orders.is_empty());

    // The customer's other choice: continue without the coupon.
    let mut without = payload.clone();
    without.coupon_code = None;
    let order = checkout(&db, without, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    assert_eq!(discount_of(&db, order).await, 0);
}

/// The stock and the coupon are checked again after Razorpay's order is made, when nobody has seen
/// it yet.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r22_out_of_stock_can_be_tried_again_when_it_is_back() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    for mode in ["prepaid", "cod"] {
        let (mut payload, variant) = checkout_fixture(&db).await;
        payload.payment_mode = Some(mode.into());
        let key = uuid::Uuid::new_v4().to_string();
        let set_stock = |n: i64| {
            run_sql(
                &db,
                "UPDATE Inventory SET QuantityAvailable = ? WHERE VariantID = ?",
                vec![n.into(), variant.into()],
            )
        };
        set_stock(0).await;
        for _ in 0..2 {
            let refused = checkout(&db, payload.clone(), &key).await.unwrap_err();
            assert_eq!(refused.code(), tonic::Code::FailedPrecondition);
            assert!(refused.message().contains("stock"), "{mode}: {refused}");
        }
        set_stock(3).await;
        let order = checkout(&db, payload.clone(), &key).await.unwrap();
        let replay = checkout(&db, payload.clone(), &key).await.unwrap();
        assert_eq!(order, replay, "{mode}");
        assert_eq!(order_count(&db, payload.user_id).await, 1, "{mode}");
        assert_eq!(stock(&db, variant).await, 2, "{mode}");
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r22_only_an_unclear_answer_from_razorpay_stays_unresolved() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let (payload, _) = checkout_fixture(&db).await;
    let key = uuid::Uuid::new_v4().to_string();
    // Razorpay said no, so nothing was created.
    for status in [400, 401, 429] {
        p.state.lock().unwrap().refuse_orders = Some(status);
        let refused = checkout(&db, payload.clone(), &key).await.unwrap_err();
        assert!(!refused.message().contains("unresolved"), "{refused}");
        assert!(!refused.message().contains("secret detail"), "{refused}");
    }
    p.state.lock().unwrap().refuse_orders = None;
    checkout(&db, payload.clone(), &key).await.unwrap();
    assert_eq!(order_count(&db, payload.user_id).await, 1);

    // A server error says nothing about whether the payment order exists.
    let (payload, _) = checkout_fixture(&db).await;
    p.state.lock().unwrap().refuse_orders = Some(500);
    assert!(checkout(&db, payload.clone(), &key).await.is_err());
    p.state.lock().unwrap().refuse_orders = None;
    let again = checkout(&db, payload, &key).await.unwrap_err();
    assert!(again.message().contains("unresolved"), "{again}");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r22_an_online_order_under_one_rupee_says_so() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let mut env = Env::new();
    env.set("FREE_SHIPPING_THRESHOLD_MINOR", "10");
    let (payload, variant) = checkout_fixture(&db).await;
    run_sql(
        &db,
        "UPDATE Products SET price_paise = 50 WHERE ProductID = (SELECT ProductID FROM ProductVariants WHERE VariantID = ?)",
        vec![variant.into()],
    )
    .await;
    let key = uuid::Uuid::new_v4().to_string();
    for _ in 0..2 {
        let refused = checkout(&db, payload.clone(), &key).await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition);
        assert!(refused.message().contains("₹1"), "{refused}");
    }
    assert!(p.state.lock().unwrap().orders.is_empty());
}

// ---- L35: coupons an admin saves. ----

fn new_coupon() -> proto::proto::core::CreateCouponRequest {
    proto::proto::core::CreateCouponRequest {
        code: format!("L35{}", uuid::Uuid::new_v4().simple()),
        discount_type: "percentage".into(),
        discount_value: 10,
        starts_at: "2026-12-01T00:00:00Z".into(),
        ..Default::default()
    }
}

async fn save_coupon(
    db: &DatabaseConnection,
    coupon: proto::proto::core::CreateCouponRequest,
) -> Result<i64, tonic::Status> {
    let txn = db.begin().await.unwrap();
    core_operations::handlers::coupons::create_coupon(&txn, Request::new(coupon))
        .await
        .map(|r| r.into_inner().items[0].coupon_id)
    // Dropping the transaction undoes it: nothing is left behind.
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn l35_a_coupon_with_a_bad_date_or_value_is_refused() {
    let db = isolated_db().await;
    type Change = fn(&mut proto::proto::core::CreateCouponRequest);
    let bad: [(&str, Change); 11] = [
        ("date only", |c| c.ends_at = Some("2026-12-31".into())),
        ("end before start", |c| {
            c.ends_at = Some("2026-11-30T00:00:00Z".into())
        }),
        ("end equals start", |c| {
            c.ends_at = Some(c.starts_at.clone())
        }),
        ("0%", |c| c.discount_value = 0),
        ("negative percentage", |c| c.discount_value = -10),
        ("101%", |c| c.discount_value = 101),
        ("negative amount", |c| {
            c.discount_type = "fixed_amount".into();
            c.discount_value = -500;
        }),
        ("zero amount", |c| {
            c.discount_type = "fixed_amount".into();
            c.discount_value = 0;
        }),
        ("negative minimum", |c| c.min_order_value_paise = Some(-1)),
        ("negative limit", |c| c.usage_limit = Some(-1)),
        ("negative customer limit", |c| {
            c.max_uses_per_customer = Some(-1)
        }),
    ];
    for (what, change) in bad {
        let mut coupon = new_coupon();
        change(&mut coupon);
        let result = save_coupon(&db, coupon).await;
        let code = result.map_err(|e| e.code());
        assert_eq!(code, Err(tonic::Code::InvalidArgument), "{what}");
    }

    let good: [(&str, Change); 4] = [
        ("no end", |_| ()),
        ("empty end", |c| c.ends_at = Some(String::new())),
        ("100%", |c| c.discount_value = 100),
        ("a past period", |c| {
            c.discount_type = "fixed_amount".into();
            c.discount_value = 50_000;
            c.ends_at = Some("2026-12-02T00:00:00+05:30".into());
        }),
    ];
    for (what, change) in good {
        let mut coupon = new_coupon();
        change(&mut coupon);
        save_coupon(&db, coupon)
            .await
            .unwrap_or_else(|e| panic!("{what}: {e}"));
    }
}

// ---- M35: orders an admin places for a customer. ----

pub(super) fn admin_order(
    fixture: &PlaceOrderRequest,
    lines: &[(i64, i64, i64)],
) -> PlaceOrderAdminRequest {
    PlaceOrderAdminRequest {
        user_id: fixture.user_id,
        shipping_address_id: fixture.shipping_address_id,
        payment_method: "prepaid".into(),
        line_items: lines
            .iter()
            .map(
                |&(variant_id, quantity, price_paise)| PlaceOrderAdminLineItem {
                    variant_id,
                    quantity,
                    price_paise,
                },
            )
            .collect(),
        shipping_minor: None,
        applied_coupon_id: None,
        applied_coupon_code: None,
        applied_discount_paise: None,
        allow_over_limit: false,
    }
}

pub(super) async fn place_admin(
    db: &DatabaseConnection,
    order: PlaceOrderAdminRequest,
    key: Option<&str>,
) -> Result<i64, tonic::Status> {
    let mut request = Request::new(order);
    if let Some(key) = key {
        request
            .metadata_mut()
            .insert("idempotency-key", key.parse().unwrap());
    }
    core_operations::procedures::orders::place_order_admin(db, request)
        .await
        .map(|r| r.into_inner().items[0].order_id)
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m35_the_same_item_on_two_lines_takes_both_from_stock() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    let lines = [(variant, 2, 2000), (variant, 1, 1000)];
    place_admin(&db, admin_order(&fixture, &lines), None)
        .await
        .unwrap();
    assert_eq!(stock(&db, variant).await, 2);
    // Three pieces are wanted and two are left.
    let refused = place_admin(&db, admin_order(&fixture, &lines), None).await;
    assert_eq!(refused.unwrap_err().code(), tonic::Code::FailedPrecondition);
    assert_eq!(stock(&db, variant).await, 2);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m35_wrong_amounts_are_refused() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    let good = || admin_order(&fixture, &[(variant, 1, 1000)]);
    let mut cases = vec![
        admin_order(&fixture, &[(variant, 0, 1000)]),
        admin_order(&fixture, &[(variant, -2, 1000)]),
        admin_order(&fixture, &[(variant, 1, -1)]),
        admin_order(&fixture, &[(variant, 1, i64::MAX), (variant, 1, 1)]),
    ];
    cases.push(PlaceOrderAdminRequest {
        shipping_minor: Some(-1),
        ..good()
    });
    for discount in [-1, 1001] {
        cases.push(PlaceOrderAdminRequest {
            applied_discount_paise: Some(discount),
            ..good()
        });
    }
    for case in cases {
        let what = format!("{case:?}");
        let refused = place_admin(&db, case, None).await;
        let code = refused.map_err(|e| e.code());
        assert_eq!(code, Err(tonic::Code::InvalidArgument), "{what}");
    }
    assert_eq!(order_count(&db, fixture.user_id).await, 0);
    assert_eq!(stock(&db, variant).await, 5);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m35_the_discount_comes_off_the_total_and_the_lines() {
    use core_db_entities::entity::order_details;
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    let order = PlaceOrderAdminRequest {
        shipping_minor: Some(50),
        applied_discount_paise: Some(300),
        ..admin_order(&fixture, &[(variant, 2, 2000), (variant, 1, 1000)])
    };
    let id = place_admin(&db, order, None).await.unwrap();
    let saved = orders::Entity::find_by_id(id)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.subtotal_minor, 3000);
    assert_eq!(saved.grand_total_minor, 2750);
    // A cancelled item is refunded at what was paid for it.
    let mut lines: Vec<i64> = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(id))
        .all(&db)
        .await
        .unwrap()
        .iter()
        .map(|d| d.line_total_minor)
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [900, 1800]);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m35_the_address_must_be_the_customers_own() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    let (other, _) = checkout_fixture(&db).await;
    let order = PlaceOrderAdminRequest {
        shipping_address_id: other.shipping_address_id,
        ..admin_order(&fixture, &[(variant, 1, 1000)])
    };
    assert!(place_admin(&db, order, None).await.is_err());
    assert_eq!(order_count(&db, fixture.user_id).await, 0);
    assert_eq!(stock(&db, variant).await, 5);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m35_sending_the_same_order_again_makes_no_second_one() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    let order = || admin_order(&fixture, &[(variant, 1, 1000)]);
    let key = uuid::Uuid::new_v4().to_string();

    // A refused order leaves the key free.
    let too_many = admin_order(&fixture, &[(variant, 9, 9000)]);
    assert!(place_admin(&db, too_many, Some(&key)).await.is_err());

    let (a, b) = tokio::join!(
        place_admin(&db, order(), Some(&key)),
        place_admin(&db, order(), Some(&key))
    );
    let first = a.unwrap();
    assert_eq!(first, b.unwrap());
    assert_eq!(place_admin(&db, order(), Some(&key)).await.unwrap(), first);
    let changed = place_admin(
        &db,
        admin_order(&fixture, &[(variant, 2, 2000)]),
        Some(&key),
    )
    .await;
    assert_eq!(changed.unwrap_err().code(), tonic::Code::AlreadyExists);
    assert_eq!(order_count(&db, fixture.user_id).await, 1);
    assert_eq!(stock(&db, variant).await, 4);

    // Without a key, or with another one, it is a new sale.
    place_admin(&db, order(), None).await.unwrap();
    assert_eq!(order_count(&db, fixture.user_id).await, 2);
}
