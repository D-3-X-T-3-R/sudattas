//! Background jobs and the messages they send, through the real workers.
use super::*;
use core_operations::business_settings::{current, publish, BusinessSettings};
use core_operations::procedures::outbox_worker::process_pending_outbox_events;

#[derive(Default)]
struct Sent {
    /// Every address an email was sent to, refused ones included.
    tried: Vec<String>,
    delivered: Vec<String>,
}

/// A local stand-in for Resend. It refuses addresses that start with "bad".
pub(super) struct Mailbox {
    sent: Arc<Mutex<Sent>>,
    task: tokio::task::JoinHandle<()>,
    _env: Env,
}

impl Drop for Mailbox {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Mailbox {
    pub(super) async fn start() -> Self {
        let sent = Arc::new(Mutex::new(Sent::default()));
        let shared = sent.clone();
        let route = warp::post()
            .and(warp::body::json())
            .map(move |mail: Value| {
                let to = mail["to"][0].as_str().unwrap_or_default().to_string();
                let refused = to.starts_with("bad");
                let mut sent = shared.lock().unwrap();
                sent.tried.push(to.clone());
                let code = if refused {
                    warp::http::StatusCode::UNPROCESSABLE_ENTITY
                } else {
                    sent.delivered.push(to);
                    warp::http::StatusCode::OK
                };
                warp::reply::with_status(warp::reply::json(&json!({"id": "fixture"})), code)
            });
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("bind mail fake");
        let address = listener.local_addr().expect("mail fake address");
        let mut env = Env::new();
        env.set("RESEND_API_URL", format!("http://{address}/emails"));
        env.set("RESEND_API_KEY", "fixture-only");
        env.set("EMAIL_FROM", "shop@example.invalid");
        env.set("EMAIL_PROVIDER", "resend");
        Self {
            sent,
            task: tokio::spawn(warp::serve(route).incoming(listener).run()),
            _env: env,
        }
    }

    fn tries(&self, address: &str) -> usize {
        let sent = self.sent.lock().unwrap();
        sent.tried.iter().filter(|to| *to == address).count()
    }

    fn got(&self, address: &str) -> usize {
        let sent = self.sent.lock().unwrap();
        sent.delivered.iter().filter(|to| *to == address).count()
    }
}

/// Messages left by other tests must not be sent, or counted, here.
pub(super) async fn empty_outbox(db: &DatabaseConnection) {
    run_sql(
        db,
        "UPDATE OutboxEvents SET status = 'processed', published_at = UTC_TIMESTAMP() \
         WHERE status IN ('pending', 'client_verified')",
        vec![],
    )
    .await;
}

/// Queues a reminder email, created this many minutes ago.
async fn queue_email(db: &DatabaseConnection, to: &str, minutes_ago: i64) -> i64 {
    let tag = uuid::Uuid::new_v4().simple().to_string();
    run_sql(
        db,
        "INSERT INTO OutboxEvents (event_type, aggregate_type, aggregate_id, payload, status, created_at) \
         VALUES ('AbandonedCart', 'cart', ?, ?, 'pending', DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE))",
        vec![
            tag.clone().into(),
            json!({ "email": to }).to_string().into(),
            minutes_ago.into(),
        ],
    )
    .await;
    outbox_events::Entity::find()
        .filter(outbox_events::Column::AggregateId.eq(tag))
        .one(db)
        .await
        .unwrap()
        .unwrap()
        .event_id
}

async fn message(db: &DatabaseConnection, event: i64) -> outbox_events::Model {
    outbox_events::Entity::find_by_id(event)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

async fn message_status(db: &DatabaseConnection, event: i64) -> String {
    use sea_orm::ActiveEnum;
    message(db, event).await.status.to_value()
}

/// Moves the last try of a waiting message into the past.
pub(super) async fn last_tried(db: &DatabaseConnection, event: i64, minutes_ago: i64) {
    run_sql(
        db,
        "UPDATE OutboxEvents SET published_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE) \
         WHERE event_id = ?",
        vec![minutes_ago.into(), event.into()],
    )
    .await;
}

/// Admin messages waiting to be sent that are not about one order.
pub(super) async fn notices(db: &DatabaseConnection, channel: &str) -> Vec<Value> {
    outbox_events::Entity::find()
        .filter(outbox_events::Column::EventType.eq(channel))
        .filter(outbox_events::Column::AggregateType.eq("system"))
        .filter(
            outbox_events::Column::Status
                .eq(core_db_entities::entity::sea_orm_active_enums::Status::Pending),
        )
        .all(db)
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.payload)
        .collect()
}

// ---- H25: a few items that always fail must not hold up the others. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h25_undeliverable_emails_do_not_block_newer_ones() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    for n in 0..3 {
        queue_email(&db, &format!("bad{n}@example.invalid"), 10).await;
    }
    let good = queue_email(&db, "good@example.invalid", 0).await;
    for _ in 0..2 {
        process_pending_outbox_events(&db, 3).await.unwrap();
    }
    assert_eq!(message_status(&db, good).await, "processed");
    assert_eq!(mailbox.got("good@example.invalid"), 1);
    assert_eq!(mailbox.tries("bad0@example.invalid"), 1);
    empty_outbox(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h25_a_failed_email_is_tried_again_at_growing_intervals() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    // Created two hours ago and last tried one hour in: the next try is an hour after that.
    let email = queue_email(&db, "bad@example.invalid", 120).await;
    last_tried(&db, email, 50).await;
    process_pending_outbox_events(&db, 10).await.unwrap();
    assert_eq!(mailbox.tries("bad@example.invalid"), 0, "too early");
    last_tried(&db, email, 70).await;
    process_pending_outbox_events(&db, 10).await.unwrap();
    assert_eq!(mailbox.tries("bad@example.invalid"), 1);
    assert_eq!(message_status(&db, email).await, "pending");
    empty_outbox(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h25_an_email_is_given_up_after_a_day_and_an_admin_is_told() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    let email = queue_email(&db, "bad@example.invalid", 31 * 60).await;
    // A long outage of our own is not a day of failed tries.
    process_pending_outbox_events(&db, 10).await.unwrap();
    assert_eq!(message_status(&db, email).await, "pending");
    assert!(notices(&db, "AdminOrderPush").await.is_empty());

    last_tried(&db, email, 6 * 60 + 5).await;
    process_pending_outbox_events(&db, 10).await.unwrap();
    assert_eq!(message_status(&db, email).await, "failed");
    for channel in ["AdminOrderEmail", "AdminOrderPush"] {
        let told = notices(&db, channel).await;
        assert_eq!(told.len(), 1, "{channel}");
        assert!(told[0].to_string().contains("AbandonedCart"), "{}", told[0]);
    }
    // The message to the admin can be delivered, and the failed email is left alone.
    process_pending_outbox_events(&db, 10).await.unwrap();
    assert!(notices(&db, "AdminOrderEmail").await.is_empty());
    assert_eq!(mailbox.tries("bad@example.invalid"), 2);
    empty_outbox(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h25_orders_that_cannot_ship_do_not_block_newer_bookings() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    // Orders left by other tests wait until long after this one.
    run_sql(
        &db,
        "UPDATE Orders SET earliest_booking_at = '2037-01-01' WHERE fulfillment_status = 'not_created'",
        vec![],
    )
    .await;
    let unpaid = held_order(&db).await.order;
    let has_parcel = paid_fixture(&db).await.order;
    run_sql(
        &db,
        "INSERT INTO Shipments (order_id, awb_code, shiprocket_order_id, shipment_status) \
         VALUES (?, ?, ?, 'awb_assigned')",
        vec![
            has_parcel.into(),
            format!("AWB{has_parcel}").into(),
            format!("7{has_parcel}").into(),
        ],
    )
    .await;
    let ready = paid_fixture(&db).await.order;
    for order in [unpaid, has_parcel, ready] {
        run_sql(
            &db,
            "UPDATE Orders SET earliest_booking_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL 1 HOUR) \
             WHERE OrderID = ?",
            vec![order.into()],
        )
        .await;
    }
    core_operations::handlers::shipments::logistics_workflow::create_shipments_after_cancel_window_batch(&db, 1)
        .await
        .unwrap();
    let queued = "SELECT COUNT(*) AS n FROM Shipments WHERE order_id = ? \
                  AND logistics_status = 'booking_pending'";
    assert_eq!(count(&db, queued, ready).await, 1);
    assert_eq!(count(&db, queued, unpaid).await, 0);
    // Leave nothing for the booking worker tests.
    run_sql(
        &db,
        "UPDATE Shipments SET logistics_status = 'cancelled' WHERE order_id = ?",
        vec![ready.into()],
    )
    .await;
}

// ---- H24: one bad admin address must not repeat the alert for the others. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h24_a_bad_admin_address_does_not_repeat_the_alert_for_the_others() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = paid_fixture(&db).await;
    let mailbox = Mailbox::start().await;
    let saved = current();
    publish(BusinessSettings {
        notification_emails: ["first", "bad", "last"]
            .map(|name| format!("{name}@example.invalid"))
            .to_vec(),
        ..saved.clone()
    });
    empty_outbox(&db).await;
    let txn = db.begin().await.unwrap();
    core_operations::handlers::outbox::enqueue_admin_alert_required(
        &txn,
        f.order,
        f.user,
        &core_operations::notifications::admin_alert::AdminAlert::Placed,
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    for _ in 0..3 {
        process_pending_outbox_events(&db, 20).await.unwrap();
        // Long enough ago for the next try.
        run_sql(
            &db,
            "UPDATE OutboxEvents SET published_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL 7 HOUR) \
             WHERE status = 'pending' AND published_at IS NOT NULL",
            vec![],
        )
        .await;
    }
    publish(saved);
    assert_eq!(mailbox.got("first@example.invalid"), 1);
    assert_eq!(mailbox.got("last@example.invalid"), 1);
    assert_eq!(mailbox.tries("bad@example.invalid"), 3);
    empty_outbox(&db).await;
}

// ---- M28: a webhook that fails is not dropped after a few minutes. ----

/// Minutes until the next try, or `None` once the webhook is given up.
async fn next_webhook_try(db: &DatabaseConnection, event: i64) -> Option<i64> {
    let wait = count(
        db,
        "SELECT CAST(IF(exhausted, -1, ROUND(TIMESTAMPDIFF(SECOND, UTC_TIMESTAMP(6), next_attempt_at) / 60)) \
         AS SIGNED) AS n FROM WebhookVerificationV2 WHERE event_id = ?",
        event,
    )
    .await;
    (wait >= 0).then_some(wait)
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m28_a_failing_webhook_is_retried_for_days_and_an_admin_is_told() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    empty_outbox(&db).await;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let body = json!({"event": "refund.processed", "payload": {"refund": {"entity": {
        "id": format!("rfnd_{id}"), "payment_id": format!("pay_{id}"), "amount": 100,
        "currency": "INR", "status": "processed"}}}});
    let again = webhook_request(body.clone(), &format!("m28_{id}"));
    let first = ingest(&db, webhook_request(body, &format!("m28_{id}"))).await;
    let event = first.unwrap().items.remove(0);
    assert_eq!(event.status, "failed", "nothing here knows this payment");

    let mut waited = 0;
    let mut told_after = None;
    let mut first_wait = None;
    for _ in 0..200 {
        let Some(wait) = next_webhook_try(&db, event.event_id).await else {
            break;
        };
        first_wait.get_or_insert(wait);
        if told_after.is_none() && !notices(&db, "AdminOrderPush").await.is_empty() {
            told_after = Some(waited);
        }
        waited += wait;
        let txn = db.begin().await.unwrap();
        core_operations::handlers::webhooks::ingest_webhook::replay_verified_event_by_id(
            &txn,
            event.event_id,
        )
        .await
        .unwrap();
        txn.commit().await.unwrap();
    }
    assert_eq!(next_webhook_try(&db, event.event_id).await, None);
    assert!(first_wait.unwrap() <= 2, "a short fault is soon over");
    assert!(waited >= 24 * 60, "given up after {waited} minutes");
    let told_after = told_after.expect("nobody was told");
    assert!((30..=180).contains(&told_after), "told after {told_after}");
    // Once while it is still being tried, and once when it is given up.
    let told = notices(&db, "AdminOrderPush").await;
    assert_eq!(told.len(), 2, "{told:?}");
    for notice in &told {
        assert!(notice.to_string().contains("refund.processed"), "{notice}");
    }
    // Sent again by Razorpay: it is tried again, without another alert.
    let tries =
        "SELECT CAST(attempts AS SIGNED) AS n FROM WebhookVerificationV2 WHERE event_id = ?";
    let before = count(&db, tries, event.event_id).await;
    ingest(&db, again).await.unwrap();
    assert_eq!(count(&db, tries, event.event_id).await, before + 1);
    assert_eq!(notices(&db, "AdminOrderPush").await.len(), 2);
    empty_outbox(&db).await;
}
