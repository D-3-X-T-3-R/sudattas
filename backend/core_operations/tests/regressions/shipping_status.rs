//! H18: what each Shiprocket status does to an order, through the real webhook entry point.
//! Numbers and meanings come from `docs/shiprocket-status-codes.md`.
use super::*;
use core_db_entities::entity::shipments;

pub(super) struct Parcel {
    pub(super) order: i64,
    user: i64,
    variant: i64,
    pub(super) awb: String,
}

/// A paid order, already booked with the courier and waiting for pickup.
pub(super) async fn booked_parcel(db: &DatabaseConnection) -> Parcel {
    let hold = held_order(db).await;
    let txn = db.begin().await.unwrap();
    for name in [
        "processing",
        "shipped",
        "delivered",
        "refunded",
        "cancel_pending_logistics",
    ] {
        ensure_order_status_row(&txn, name).await;
    }
    txn.commit().await.unwrap();
    let paid = PaymentFixture {
        order: hold.order,
        user: hold.user,
        intent: intent_of(db, hold.order).await.intent_id,
        gateway: hold.gateway.clone(),
        payment: format!("pay_{}", uuid::Uuid::new_v4().simple()),
    };
    let request = webhook_request(capture_body(&paid), &format!("paid_{}", hold.order));
    assert_event_processed(ingest(db, request).await.unwrap());
    let awb = format!("AWB{}", uuid::Uuid::new_v4().simple());
    run_sql(
        db,
        "INSERT INTO Shipments (order_id, awb_code, shiprocket_order_id, shiprocket_external_order_id, \
         shiprocket_status_id, shipment_status, logistics_status, can_customer_cancel) \
         VALUES (?, ?, ?, ?, 1, 'awb_assigned', 'booked', 1)",
        vec![
            hold.order.into(),
            awb.clone().into(),
            format!("7{}", hold.order).into(),
            format!("8{}", hold.order).into(),
        ],
    )
    .await;
    run_sql(
        db,
        "UPDATE Orders SET fulfillment_status = 'booked' WHERE OrderID = ?",
        vec![hold.order.into()],
    )
    .await;
    Parcel {
        order: hold.order,
        user: hold.user,
        variant: hold.variant,
        awb,
    }
}

/// Closes the refunds these tests queued, and no others: the refund worker tests need an empty queue.
async fn close_refunds(db: &DatabaseConnection) {
    run_sql(
        db,
        "UPDATE RefundAttempts r JOIN Shipments s ON s.order_id = r.order_id \
         SET r.status = 'processed' \
         WHERE r.status = 'pending_external' AND s.shiprocket_order_id = CONCAT('7', s.order_id)",
        vec![],
    )
    .await;
}

/// The gRPC service, which retries a webhook that lost a database deadlock. `ingest` does not.
pub(super) async fn webhook_service() -> Arc<core_operations::MyGRPCServices> {
    let mut service = core_operations::MyGRPCServices::default();
    service.init(Arc::new(isolated_db().await)).await.unwrap();
    Arc::new(service)
}

async fn deliver_webhook(db: &DatabaseConnection, payload: Value, token: &str) -> String {
    let request = IngestWebhookRequest {
        provider: "shiprocket".into(),
        event_type: "shiprocket.update".into(),
        webhook_id: uuid::Uuid::new_v4().to_string(),
        payload_json: payload.to_string(),
        signature_verified: true,
        provider_event_id: None,
        raw_signature: Some(token.into()),
    };
    ingest(db, request).await.unwrap().items.remove(0).status
}

async fn update(db: &DatabaseConnection, payload: Value) {
    assert_eq!(
        deliver_webhook(db, payload, WEBHOOK_SECRET).await,
        "processed"
    );
}

/// The courier reports a status, without any scan times.
async fn report(db: &DatabaseConnection, p: &Parcel, id: i32, label: &str) {
    update(
        db,
        json!({"awb": p.awb, "shipment_status_id": id, "shipment_status": label,
               "current_status": label, "is_return": 0, "scans": null}),
    )
    .await;
}

/// The same, with the time of the scan (`2027-01-01 <time>` in India).
async fn report_at(db: &DatabaseConnection, p: &Parcel, id: i32, time: &str) {
    let date = format!("2027-01-01 {time}");
    update(
        db,
        json!({"awb": p.awb, "shipment_status_id": id, "is_return": 0, "date": date,
               "scans": [{"date": date, "activity": "scan", "sr-status": id.to_string()}]}),
    )
    .await;
}

async fn shipment_of(db: &DatabaseConnection, p: &Parcel) -> shipments::Model {
    shipments::Entity::find()
        .filter(shipments::Column::OrderId.eq(p.order))
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

async fn line(db: &DatabaseConnection, p: &Parcel) -> String {
    use sea_orm::ActiveEnum;
    shipment_of(db, p).await.shipment_status.to_value()
}

async fn stock(db: &DatabaseConnection, p: &Parcel) -> i64 {
    count(
        db,
        "SELECT CAST(SUM(QuantityAvailable) AS SIGNED) AS n FROM Inventory WHERE VariantID = ?",
        p.variant,
    )
    .await
}

async fn refunds_queued(db: &DatabaseConnection, p: &Parcel) -> i64 {
    count(
        db,
        "SELECT COUNT(*) AS n FROM RefundAttempts WHERE order_id = ?",
        p.order,
    )
    .await
}

/// (emails, pushes) telling an admin that this parcel needs them.
async fn alerts(db: &DatabaseConnection, p: &Parcel) -> (i64, i64) {
    let n = |kind: &str| {
        format!(
            "SELECT COUNT(*) AS n FROM OutboxEvents WHERE aggregate_id = ? \
             AND event_type = '{kind}' AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.kind')) = 'shipment_problem'"
        )
    };
    (
        count(db, &n("AdminOrderEmail"), p.order).await,
        count(db, &n("AdminOrderPush"), p.order).await,
    )
}

/// The order was not cancelled, refunded or restocked.
async fn assert_order_untouched(db: &DatabaseConnection, p: &Parcel, left: i64, why: &str) {
    let status = order_status(db, p.order).await;
    assert!(
        ["confirmed", "processing", "shipped"].contains(&status.as_str()),
        "{why}: order became {status}"
    );
    assert_eq!(refunds_queued(db, p).await, 0, "{why}: refunded");
    assert_eq!(stock(db, p).await, left, "{why}: restocked");
}

/// The customer cancelled, and the cancellation has been sent to Shiprocket.
async fn ask_courier_to_cancel(db: &DatabaseConnection, p: &Parcel) {
    let txn = db.begin().await.unwrap();
    let asked = core_operations::handlers::shipments::cancel_order_via_logistics(
        &txn,
        p.order,
        Some(p.user),
    )
    .await;
    assert_eq!(asked.unwrap_err().code(), tonic::Code::Unavailable);
    txn.commit().await.unwrap();
    assert_eq!(order_status(db, p.order).await, "cancel_pending_logistics");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_only_a_parcel_that_is_back_or_cancelled_can_refund_an_order() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for (id, label) in [
        (13, "PICKUP ERROR"),
        (15, "PICKUP RESCHEDULED"),
        (16, "CANCELLATION REQUESTED"),
        (20, "PICKUP EXCEPTION"),
        (45, "CANCELLED BEFORE DISPATCH"),
        (74, "RTO REQUESTED"),
        (75, "RTO LOCK"),
        (9, "RTO INITIATED"),
        (46, "RTO IN TRANSIT"),
        (78, "REACHED BACK AT SELLER CITY"),
        (41, "RTO OFD"),
        (40, "RTO NDR"),
        (91, "RETURNED TO WAREHOUSE"),
        (76, "UNTRACEABLE"),
        (93, "WAREHOUSE LOST"),
    ] {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        report(&db, &p, id, label).await;
        assert_order_untouched(&db, &p, left, label).await;
        assert_eq!(shipment_of(&db, &p).await.shiprocket_status_id, Some(id));
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_statuses_before_pickup_do_not_mark_the_order_shipped() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for id in [1, 2, 3, 4, 5, 15, 19, 27, 45] {
        let p = booked_parcel(&db).await;
        report(&db, &p, id, "").await;
        assert_eq!(order_status(&db, p.order).await, "confirmed", "status {id}");
    }
    let p = booked_parcel(&db).await;
    report(&db, &p, 42, "PICKED UP").await;
    assert_eq!(order_status(&db, p.order).await, "shipped");
    assert_eq!(shipment_of(&db, &p).await.can_customer_cancel, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_a_parcel_back_with_us_is_refunded_and_restocked_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    report(&db, &p, 42, "PICKED UP").await;
    report(&db, &p, 9, "RTO INITIATED").await;
    assert_order_untouched(&db, &p, left, "on its way back").await;
    for (id, label) in [
        (10, "RTO DELIVERED"),
        (10, "RTO DELIVERED"),
        (14, "RTO ACK"),
    ] {
        report(&db, &p, id, label).await;
        assert_eq!(order_status(&db, p.order).await, "cancelled");
        assert_eq!(refunds_queued(&db, &p).await, 1);
        assert_eq!(stock(&db, &p).await, left + 1);
        assert_eq!(line(&db, &p).await, "rto_delivered");
    }
    assert_eq!(alerts(&db, &p).await, (0, 0));
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_an_acknowledged_return_without_the_delivery_update_asks_an_admin() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    report_at(&db, &p, 14, "12:00:00").await;
    assert_order_untouched(&db, &p, left, "RTO acknowledged").await;
    assert_eq!(alerts(&db, &p).await, (1, 1));
    // The missing update turns up late.
    report_at(&db, &p, 10, "11:00:00").await;
    assert_eq!(refunds_queued(&db, &p).await, 1);
    assert_eq!(stock(&db, &p).await, left + 1);
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_a_cancelled_shipment_refunds_only_when_we_asked_for_it() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;

    // Shiprocket cancels shipments by itself when the pickup never happened.
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    for _ in 0..2 {
        report(&db, &p, 8, "CANCELLED").await;
        assert_order_untouched(&db, &p, left, "not our cancellation").await;
        assert_eq!(alerts(&db, &p).await, (1, 1), "one alert, not one per copy");
    }
    assert_eq!(line(&db, &p).await, "cancelled");

    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    ask_courier_to_cancel(&db, &p).await;
    for _ in 0..2 {
        report(&db, &p, 8, "CANCELLED").await;
        assert_eq!(order_status(&db, p.order).await, "cancelled");
        assert_eq!(refunds_queued(&db, &p).await, 1);
        assert_eq!(stock(&db, &p).await, left + 1);
    }
    assert_eq!(alerts(&db, &p).await, (0, 0));
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_lost_damaged_or_partly_delivered_parcels_go_to_an_admin() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for id in [12, 23, 24, 25, 44, 87] {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        report(&db, &p, 42, "PICKED UP").await;
        for _ in 0..2 {
            report(&db, &p, id, "").await;
            assert_order_untouched(&db, &p, left, &format!("status {id}")).await;
            assert_eq!(alerts(&db, &p).await, (1, 1), "status {id}");
        }
        assert_eq!(shipment_of(&db, &p).await.delivered_at, None);
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_late_updates_cannot_undo_a_finished_parcel() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;

    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    report(&db, &p, 7, "DELIVERED").await;
    run_sql(
        &db,
        "UPDATE Shipments SET delivered_at = '2026-12-30 10:00:00' WHERE order_id = ?",
        vec![p.order.into()],
    )
    .await;
    let delivered_at = shipment_of(&db, &p).await.delivered_at;
    for id in [7, 18, 42, 9, 21, 999] {
        report(&db, &p, id, "").await;
        let row = shipment_of(&db, &p).await;
        assert_eq!(line(&db, &p).await, "delivered", "after {id}");
        assert_eq!(row.shiprocket_status_id, Some(7), "after {id}");
        assert_eq!(row.delivered_at, delivered_at, "after {id}");
        assert_eq!(order_status(&db, p.order).await, "delivered", "after {id}");
    }
    // Two different endings cannot both be right, so a person has to look.
    for _ in 0..2 {
        report(&db, &p, 10, "RTO DELIVERED").await;
        assert_eq!(line(&db, &p).await, "delivered");
        assert_eq!(refunds_queued(&db, &p).await, 0);
        assert_eq!(stock(&db, &p).await, left);
        assert_eq!(alerts(&db, &p).await, (1, 1));
    }

    let p = booked_parcel(&db).await;
    ask_courier_to_cancel(&db, &p).await;
    report(&db, &p, 8, "CANCELLED").await;
    for id in [16, 19, 18] {
        report(&db, &p, id, "").await;
        assert_eq!(line(&db, &p).await, "cancelled", "after {id}");
        assert_eq!(order_status(&db, p.order).await, "cancelled");
    }

    let p = booked_parcel(&db).await;
    report(&db, &p, 10, "RTO DELIVERED").await;
    for id in [41, 46, 18] {
        report(&db, &p, id, "").await;
        assert_eq!(line(&db, &p).await, "rto_delivered", "after {id}");
        assert_eq!(refunds_queued(&db, &p).await, 1);
    }
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_an_older_update_does_not_replace_a_newer_one() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    report_at(&db, &p, 42, "09:00:00").await;
    report_at(&db, &p, 17, "15:00:00").await;
    report_at(&db, &p, 18, "12:00:00").await;
    assert_eq!(line(&db, &p).await, "out_for_delivery");
    report_at(&db, &p, 21, "16:00:00").await;
    assert_eq!(shipment_of(&db, &p).await.shiprocket_status_id, Some(21));

    // Without times: a picked-up parcel does not go back to waiting for pickup.
    let p = booked_parcel(&db).await;
    report(&db, &p, 42, "PICKED UP").await;
    for id in [3, 19, 15, 16] {
        report(&db, &p, id, "").await;
        assert_eq!(line(&db, &p).await, "picked_up", "after {id}");
        assert_eq!(shipment_of(&db, &p).await.can_customer_cancel, 0);
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_a_parcel_with_the_courier_cannot_be_cancelled_again() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for id in [19, 6, 18, 38, 17, 21, 22, 39, 76, 77, 9, 46] {
        let p = booked_parcel(&db).await;
        report(&db, &p, id, "").await;
        let row = shipment_of(&db, &p).await;
        assert_eq!(row.can_customer_cancel, 0, "status {id}");
    }
    for id in [3, 4, 15, 20] {
        let p = booked_parcel(&db).await;
        report(&db, &p, id, "").await;
        let row = shipment_of(&db, &p).await;
        assert_eq!(row.can_customer_cancel, 1, "status {id}");
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_updates_do_not_drop_a_cancellation_we_are_still_waiting_for() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    ask_courier_to_cancel(&db, &p).await;
    for id in [4, 16, 42] {
        report(&db, &p, id, "").await;
        assert_eq!(
            shipment_of(&db, &p).await.logistics_status.as_deref(),
            Some("cancel_pending_logistics"),
            "after {id}"
        );
        assert_eq!(order_status(&db, p.order).await, "cancel_pending_logistics");
        assert_eq!(refunds_queued(&db, &p).await, 0);
    }
    // It was delivered anyway: nobody is refunded automatically, but someone is told.
    report(&db, &p, 7, "DELIVERED").await;
    assert_eq!(refunds_queued(&db, &p).await, 0);
    assert_eq!(alerts(&db, &p).await, (1, 1));
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_unknown_numbers_and_wording_change_nothing() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    report(&db, &p, 42, "PICKED UP").await;
    let before = line(&db, &p).await;
    report(&db, &p, 999, "RTO cancelled, returned to seller").await;
    assert_order_untouched(&db, &p, left, "unknown number").await;
    assert_eq!(line(&db, &p).await, before);
    let row = shipment_of(&db, &p).await;
    assert_eq!(
        row.shiprocket_status_id,
        Some(999),
        "kept for a person to read"
    );
    let shown = core_operations::handlers::shipments::create_shipment::model_to_response(row);
    assert_eq!(shown.status, "picked_up");
    assert!(
        !shown.customer_tracking_status.contains("999"),
        "{}",
        shown.customer_tracking_status
    );
    // The next known update still works.
    report(&db, &p, 17, "OUT FOR DELIVERY").await;
    assert_eq!(line(&db, &p).await, "out_for_delivery");

    // `current_status_id` is a different list: 15 there means RTO INITIATED, 7 DELIVERED.
    for (order_code, text) in [(7, "DELIVERED"), (5, "CANCELED"), (16, "RTO DELIVERED")] {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        update(
            &db,
            json!({"awb": p.awb, "current_status_id": order_code, "current_status": text,
                   "order_status": text, "scans": []}),
        )
        .await;
        assert_order_untouched(&db, &p, left, text).await;
        assert_eq!(line(&db, &p).await, "awb_assigned", "{text}");
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_odd_payloads_are_accepted_without_harm() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    for id in [
        json!("NA"),
        json!(""),
        json!(null),
        json!(99999999999_i64),
        json!(-1),
        json!([7]),
    ] {
        update(
            &db,
            json!({"awb": p.awb, "shipment_status_id": id, "scans": null}),
        )
        .await;
        assert_eq!(line(&db, &p).await, "awb_assigned", "{id}");
    }
    assert_order_untouched(&db, &p, left, "odd status").await;
    // Shiprocket's own setup test.
    let order_ref = orders::Entity::find_by_id(p.order)
        .one(&db)
        .await
        .unwrap()
        .unwrap()
        .public_order_ref;
    update(
        &db,
        json!({"awb": "123456", "order_id": order_ref, "shipment_status_id": 7}),
    )
    .await;
    // A return order from the customer (an exchange) is not this sale being delivered.
    update(
        &db,
        json!({"awb": "OTHER", "order_id": order_ref, "shipment_status_id": 7, "is_return": 1}),
    )
    .await;
    // Shiprocket's order number is not its shipment number.
    update(
        &db,
        json!({"sr_order_id": format!("7{}", p.order), "shipment_status_id": 7}),
    )
    .await;
    assert_eq!(line(&db, &p).await, "awb_assigned");
    assert_eq!(order_status(&db, p.order).await, "confirmed");
    // Numbers may arrive as text, and the order number as a number.
    update(
        &db,
        json!({"sr_order_id": format!("8{}", p.order).parse::<i64>().unwrap(),
               "shipment_status_id": "42"}),
    )
    .await;
    assert_eq!(line(&db, &p).await, "picked_up");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_a_wrong_token_or_a_repeated_event_has_no_effect() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    let payload = json!({"awb": p.awb, "shipment_status_id": 10});
    for token in ["wrong", ""] {
        let txn = db.begin().await.unwrap();
        let _ = ingest_webhook(
            &txn,
            Request::new(IngestWebhookRequest {
                provider: "shiprocket".into(),
                event_type: "shiprocket.update".into(),
                webhook_id: uuid::Uuid::new_v4().to_string(),
                payload_json: payload.to_string(),
                signature_verified: true,
                provider_event_id: None,
                raw_signature: Some(token.into()),
            }),
        )
        .await;
        txn.commit().await.unwrap();
        assert_order_untouched(&db, &p, left, "bad token").await;
    }
    let request = IngestWebhookRequest {
        provider: "shiprocket".into(),
        event_type: "shiprocket.update".into(),
        webhook_id: format!("same_{}", p.order),
        payload_json: payload.to_string(),
        signature_verified: true,
        provider_event_id: None,
        raw_signature: Some(WEBHOOK_SECRET.into()),
    };
    for _ in 0..2 {
        assert_event_processed(ingest(&db, request.clone()).await.unwrap());
        assert_eq!(refunds_queued(&db, &p).await, 1);
        assert_eq!(stock(&db, &p).await, left + 1);
    }
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_copies_arriving_together_act_once() {
    use proto::proto::core::grpc_services_server::GrpcServices;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let service = webhook_service().await;
    let send = |payload: Value| {
        let request = IngestWebhookRequest {
            provider: "shiprocket".into(),
            event_type: "shiprocket.update".into(),
            webhook_id: uuid::Uuid::new_v4().to_string(),
            payload_json: payload.to_string(),
            signature_verified: true,
            provider_event_id: None,
            raw_signature: Some(WEBHOOK_SECRET.into()),
        };
        let service = service.clone();
        async move {
            let saved = service.ingest_webhook(Request::new(request)).await;
            assert_event_processed(saved.unwrap().into_inner());
        }
    };
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    let returned = json!({"awb": p.awb, "shipment_status_id": 10});
    tokio::join!(
        send(returned.clone()),
        send(returned.clone()),
        send(returned)
    );
    assert_eq!(refunds_queued(&db, &p).await, 1);
    assert_eq!(stock(&db, &p).await, left + 1);

    let p = booked_parcel(&db).await;
    let lost = json!({"awb": p.awb, "shipment_status_id": 12});
    tokio::join!(send(lost.clone()), send(lost.clone()), send(lost));
    assert_eq!(alerts(&db, &p).await, (1, 1));
    close_refunds(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h18_looking_a_parcel_up_has_the_same_effect_as_its_webhook() {
    use core_operations::handlers::shipments::sync_order_shipments_from_shiprocket as sync;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let answer = |v: Value| provider.state.lock().unwrap().tracking = v;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;

    answer(
        json!({"tracking_data": {"track_status": 0, "shipment_status": 0,
        "error": "Aahh! There is no activities found in our DB."}}),
    );
    sync(&db, p.order).await.unwrap();
    assert_eq!(line(&db, &p).await, "awb_assigned");

    answer(
        json!({"tracking_data": {"track_status": 1, "shipment_status": "17",
        "shipment_track": [{"current_status": "Out for Delivery"}],
        "shipment_track_activities": [
            {"date": "2027-01-01 10:00:00", "activity": "Out", "sr-status": "17"}]}}),
    );
    sync(&db, p.order).await.unwrap();
    assert_eq!(line(&db, &p).await, "out_for_delivery");

    answer(json!({"tracking_data": {"track_status": 1, "shipment_status": 10}}));
    sync(&db, p.order).await.unwrap();
    assert_eq!(line(&db, &p).await, "rto_delivered");
    assert_eq!(refunds_queued(&db, &p).await, 1);
    // The webhook that was late adds nothing.
    report(&db, &p, 10, "RTO DELIVERED").await;
    assert_eq!(refunds_queued(&db, &p).await, 1);
    assert_eq!(stock(&db, &p).await, left + 1);
    close_refunds(&db).await;
}

/// Shiprocket does not send a failed webhook again, so none may be lost to a database deadlock.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "isolated MySQL"]
async fn h18_updates_arriving_together_are_all_kept() {
    use proto::proto::core::grpc_services_server::GrpcServices;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let service = webhook_service().await;
    for round in 0..8 {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        let sends = (0..4).map(|n| {
            let service = service.clone();
            // Neighbouring ids wait for the same gap in the index.
            let request = IngestWebhookRequest {
                provider: "shiprocket".into(),
                event_type: "shiprocket.update".into(),
                webhook_id: format!("zz{}_{n}", p.order),
                payload_json: json!({"awb": p.awb, "shipment_status_id": 10, "n": n}).to_string(),
                signature_verified: true,
                provider_event_id: None,
                raw_signature: Some(WEBHOOK_SECRET.into()),
            };
            tokio::spawn(async move { service.ingest_webhook(Request::new(request)).await })
        });
        for sent in sends.collect::<Vec<_>>() {
            let saved = sent.await.unwrap();
            let saved = saved.unwrap_or_else(|e| panic!("round {round}: update lost: {e}"));
            assert_event_processed(saved.into_inner());
        }
        assert_eq!(refunds_queued(&db, &p).await, 1);
        assert_eq!(stock(&db, &p).await, left + 1);
    }
    close_refunds(&db).await;
}

/// What the "Edit shipment" form does.
async fn edit_awb(db: &DatabaseConnection, p: &Parcel, awb: &str) -> Result<(), tonic::Status> {
    let shipment_id = shipment_of(db, p).await.shipment_id;
    let txn = db.begin().await.unwrap();
    let request = proto::proto::core::UpdateShipmentRequest {
        shipment_id,
        shiprocket_order_id: None,
        awb_code: Some(awb.into()),
        carrier: Some("New courier".into()),
        status: None,
        tracking_events_json: None,
        shiprocket_status_id: None,
        shiprocket_status_label: None,
    };
    core_operations::handlers::shipments::update_shipment(&txn, Request::new(request)).await?;
    txn.commit().await.unwrap();
    Ok(())
}

/// R9: a late "cancelled" for an earlier tracking number also names our order.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r9_an_update_for_another_tracking_number_is_ignored() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    let reference = orders::Entity::find_by_id(p.order)
        .one(&db)
        .await
        .unwrap()
        .unwrap()
        .public_order_ref;
    for (key, value) in [
        ("order_id", reference),
        ("shipment_id", format!("7{}", p.order)),
        ("sr_order_id", format!("8{}", p.order)),
    ] {
        let mut old = json!({"awb": format!("OLD{}", p.order), "shipment_status_id": 8});
        old[key] = json!(value);
        update(&db, old).await;
        assert_eq!(line(&db, &p).await, "awb_assigned", "matched by {key}");
        // Without a tracking number the reference is all there is, so it still counts.
        let mut ours = json!({"shipment_status_id": 2});
        ours[key] = json!(value);
        update(&db, ours).await;
        assert_eq!(shipment_of(&db, &p).await.shiprocket_status_id, Some(2));
        report(&db, &p, 1, "AWB ASSIGNED").await;
    }
    assert_order_untouched(&db, &p, left, "old tracking number").await;
    assert_eq!(alerts(&db, &p).await, (0, 0));
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r9_a_new_tracking_number_ships_the_order_again() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let mut p = booked_parcel(&db).await;
    let left = stock(&db, &p).await;
    let old = Parcel {
        awb: p.awb.clone(),
        ..p
    };
    report(&db, &p, 8, "CANCELLED").await;
    assert_eq!(line(&db, &p).await, "cancelled");

    // Only a different number starts a new parcel.
    edit_awb(&db, &p, &p.awb).await.unwrap();
    assert_eq!(line(&db, &p).await, "cancelled");

    p.awb = format!("NEW{}", uuid::Uuid::new_v4().simple());
    edit_awb(&db, &p, &format!(" {} ", p.awb)).await.unwrap();
    let parcel = shipment_of(&db, &p).await;
    assert_eq!(line(&db, &p).await, "awb_assigned");
    assert_eq!(parcel.awb_code.as_deref(), Some(p.awb.as_str()));
    assert_eq!(parcel.logistics_status.as_deref(), Some("booked"));
    assert_eq!(parcel.can_customer_cancel, 1);
    assert_eq!(parcel.shiprocket_status_id, None);
    assert_eq!(
        parcel.shiprocket_external_order_id, None,
        "the new parcel can belong to another Shiprocket order"
    );

    report(&db, &p, 42, "PICKED UP").await;
    assert_eq!(order_status(&db, p.order).await, "shipped");
    report(&db, &old, 8, "CANCELLED").await;
    assert_eq!(line(&db, &p).await, "picked_up");
    assert_order_untouched(&db, &p, left, "shipped again").await;
}

/// R12: "AWB assigned" says nothing about the pickup we still have to ask for.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r12_an_early_courier_update_does_not_end_the_pickup_retries() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    run_sql(
        &db,
        "UPDATE Shipments SET logistics_status = 'pickup_pending' WHERE order_id = ?",
        vec![p.order.into()],
    )
    .await;
    for (id, expected) in [(1, "pickup_pending"), (3, "pickup_scheduled")] {
        report(&db, &p, id, "").await;
        let row = shipment_of(&db, &p).await;
        assert_eq!(row.logistics_status.as_deref(), Some(expected));
        assert_eq!(row.can_customer_cancel, 1);
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r9_a_cancelled_order_gets_no_new_tracking_number() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    ask_courier_to_cancel(&db, &p).await;
    for finished in [false, true] {
        if finished {
            report(&db, &p, 8, "CANCELLED").await;
        }
        let refused = edit_awb(&db, &p, "NEW-FOR-CANCELLED").await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition);
        assert_eq!(shipment_of(&db, &p).await.awb_code, Some(p.awb.clone()));
    }
    close_refunds(&db).await;
}

// ---- R8 / M24: a courier update and a cancellation for one order must not block each other. ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "isolated MySQL"]
async fn r8_a_courier_update_waits_for_a_cancellation_instead_of_blocking_it() {
    use sea_orm::QuerySelect;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    // Cancelling locks the order first, and its shipment a moment later.
    let cancelling = db.begin().await.unwrap();
    orders::Entity::find_by_id(p.order)
        .lock(sea_orm::sea_query::LockType::Update)
        .one(&cancelling)
        .await
        .unwrap();
    let (other, awb) = (isolated_db().await, p.awb.clone());
    let courier = tokio::spawn(async move {
        let payload = json!({"awb": awb, "shipment_status_id": 42, "is_return": 0});
        deliver_webhook(&other, payload, WEBHOOK_SECRET).await
    });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    shipments::Entity::find()
        .filter(shipments::Column::OrderId.eq(p.order))
        .lock(sea_orm::sea_query::LockType::Update)
        .one(&cancelling)
        .await
        .expect("the courier update took the shipment while waiting for the order");
    cancelling.commit().await.unwrap();
    assert_eq!(courier.await.unwrap(), "processed");
    assert_eq!(order_status(&db, p.order).await, "shipped");
}

async fn count_events(db: &DatabaseConnection, p: &Parcel, kind: &str) -> i64 {
    let sql = format!(
        "SELECT COUNT(*) AS n FROM OrderEvents WHERE order_id = ? AND event_type = '{kind}'"
    );
    count(db, &sql, p.order).await
}

/// R13: the courier never finished these, so nobody could cancel the order.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r13_an_admin_can_cancel_an_order_whose_parcel_is_stuck() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for id in [16, 45, 76, 93] {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        report(&db, &p, id, "").await;
        let customer = cancel(&db, p.order, Some(p.user)).await.unwrap_err();
        assert_eq!(customer.code(), tonic::Code::FailedPrecondition, "{id}");

        cancel(&db, p.order, None).await.unwrap();
        // Shiprocket is asked first; the money waits for its answer.
        assert_eq!(
            order_status(&db, p.order).await,
            "cancel_pending_logistics",
            "{id}"
        );
        assert_eq!(refunds_queued(&db, &p).await, 0, "{id}");
        assert_eq!(stock(&db, &p).await, left, "{id}");
    }
    // A parcel that is moving normally still cannot be cancelled.
    let p = booked_parcel(&db).await;
    report(&db, &p, 18, "IN TRANSIT").await;
    let moving = cancel(&db, p.order, None).await.unwrap_err();
    assert_eq!(moving.code(), tonic::Code::FailedPrecondition);
}

/// R14: the parcel of a cancelled order left anyway, and nobody was told until it was delivered.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r14_an_admin_is_told_once_when_a_closed_orders_parcel_is_moving() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for (order, shipment) in [
        ("cancelled", "awb_assigned"),
        ("refunded", "awb_assigned"),
        ("cancelled", "cancelled"),
    ] {
        let p = booked_parcel(&db).await;
        run_sql(
            &db,
            "UPDATE Orders SET StatusID = (SELECT StatusID FROM OrderStatus WHERE StatusName = ? LIMIT 1) \
             WHERE OrderID = ?",
            vec![order.into(), p.order.into()],
        )
        .await;
        run_sql(
            &db,
            "UPDATE Shipments SET shipment_status = ? WHERE order_id = ?",
            vec![shipment.into(), p.order.into()],
        )
        .await;
        for (id, time) in [(42, "10:00:00"), (18, "11:00:00"), (17, "12:00:00")] {
            report_at(&db, &p, id, time).await;
            assert_eq!(alerts(&db, &p).await, (1, 1), "{order}, {shipment}, {id}");
        }
        assert_eq!(order_status(&db, p.order).await, order);
    }
    // An old update that arrives after the cancellation is no reason to worry.
    let p = booked_parcel(&db).await;
    ask_courier_to_cancel(&db, &p).await;
    report_at(&db, &p, 8, "12:00:00").await;
    report_at(&db, &p, 42, "11:00:00").await;
    assert_eq!(order_status(&db, p.order).await, "cancelled");
    assert_eq!(alerts(&db, &p).await, (0, 0));
    close_refunds(&db).await;
}

/// Checks the parcels of this test only: the newest ones in the database.
async fn check_from(db: &DatabaseConnection, first: &Parcel, batch: u64) -> i64 {
    let after = shipment_of(db, first).await.shipment_id - 1;
    core_operations::procedures::courier_follow_up::check_parcels(db, after, batch)
        .await
        .unwrap()
}

/// Shiprocket does not send a webhook again that we missed.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn missed_courier_updates_are_found_by_asking_for_them() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let asked = || std::mem::take(&mut provider.state.lock().unwrap().lookups);

    let unknown = booked_parcel(&db).await;
    let moving = booked_parcel(&db).await;
    let lost = booked_parcel(&db).await;
    report(&db, &lost, 12, "LOST").await;
    let done = booked_parcel(&db).await;
    report(&db, &done, 7, "DELIVERED").await;
    let last = booked_parcel(&db).await;
    {
        let mut state = provider.state.lock().unwrap();
        state.failing_lookups = vec![unknown.awb.clone()];
        state.tracking = json!({"tracking_data": {"track_status": 1, "shipment_status": 7,
            "shipment_track_activities": [
                {"date": "2027-01-01 10:00:00", "activity": "Delivered", "sr-status": "7"}]}});
    }

    // Two at a time; the next run carries on where this one stopped.
    let next = check_from(&db, &unknown, 2).await;
    assert_eq!(asked(), [unknown.awb.clone(), moving.awb.clone()]);
    assert_eq!(next, shipment_of(&db, &moving).await.shipment_id);
    assert_eq!(line(&db, &unknown).await, "awb_assigned");
    assert_eq!(line(&db, &moving).await, "delivered");
    assert_eq!(order_status(&db, moving.order).await, "delivered");

    let next = core_operations::procedures::courier_follow_up::check_parcels(&db, next, 2)
        .await
        .unwrap();
    assert_eq!(
        asked(),
        std::slice::from_ref(&last.awb),
        "finished parcels are left alone"
    );
    assert_eq!(next, 0, "the run after the last parcel starts again");
}

async fn follow_up(db: &DatabaseConnection) {
    core_operations::procedures::courier_follow_up::alert_about_stuck_parcels(db)
        .await
        .unwrap();
}

/// Everything recorded about this order happened this much earlier.
async fn hours_pass(db: &DatabaseConnection, p: &Parcel, hours: i64) {
    run_sql(
        db,
        "UPDATE OrderEvents SET created_at = DATE_SUB(created_at, INTERVAL ? HOUR) WHERE order_id = ?",
        vec![hours.into(), p.order.into()],
    )
    .await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn a_parcel_stuck_for_48_hours_is_reported_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    for id in [16, 45, 76, 93] {
        let p = booked_parcel(&db).await;
        let left = stock(&db, &p).await;
        report(&db, &p, id, "").await;
        follow_up(&db).await;
        hours_pass(&db, &p, 47).await;
        // The courier repeating itself does not start the time again.
        report(&db, &p, id, "").await;
        follow_up(&db).await;
        assert_eq!(alerts(&db, &p).await, (0, 0), "status {id}, 47 hours");
        hours_pass(&db, &p, 2).await;
        for _ in 0..2 {
            follow_up(&db).await;
            assert_eq!(alerts(&db, &p).await, (1, 1), "status {id}, 49 hours");
        }
        assert_order_untouched(&db, &p, left, &format!("status {id}")).await;
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn a_parcel_that_moves_on_is_not_reported() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    report_at(&db, &p, 76, "10:00:00").await;
    hours_pass(&db, &p, 49).await;
    report_at(&db, &p, 18, "11:00:00").await;
    follow_up(&db).await;
    assert_eq!(alerts(&db, &p).await, (0, 0), "it was found");
    report_at(&db, &p, 76, "12:00:00").await;
    follow_up(&db).await;
    assert_eq!(alerts(&db, &p).await, (0, 0), "missing again, since now");
    hours_pass(&db, &p, 49).await;
    follow_up(&db).await;
    assert_eq!(alerts(&db, &p).await, (1, 1));
}

/// A cancellation that Shiprocket accepted and never confirmed keeps the refund waiting.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn an_unconfirmed_cancellation_is_reported_after_48_hours() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let p = booked_parcel(&db).await;
    ask_courier_to_cancel(&db, &p).await;
    run_sql(
        &db,
        "UPDATE Shipments SET logistics_status = 'cancel_requested' WHERE order_id = ?",
        vec![p.order.into()],
    )
    .await;
    follow_up(&db).await; // Nothing was noted yet, so the time starts here.
    follow_up(&db).await;
    assert_eq!(alerts(&db, &p).await, (0, 0));
    assert_eq!(count_events(&db, &p, "courier_waiting").await, 1);
    hours_pass(&db, &p, 49).await;
    for _ in 0..2 {
        follow_up(&db).await;
        assert_eq!(alerts(&db, &p).await, (1, 1));
    }
    assert_eq!(order_status(&db, p.order).await, "cancel_pending_logistics");
    assert_eq!(refunds_queued(&db, &p).await, 0);
}
