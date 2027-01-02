//! Payments and accounts: what must be saved even when something next to it fails, and what one
//! change must not undo in another.
use super::checkout_and_refunds::{admin_order, place_admin};
use super::jobs_and_alerts::{empty_outbox, last_tried, notices, Mailbox};
use super::*;
use core_db_entities::entity::orders;
use core_operations::procedures::outbox_worker::process_pending_outbox_events;

// ---- M26: an invoice that cannot be made must not undo a payment. ----

/// Makes every new invoice of one customer fail, until `repair`.
struct BrokenInvoices(String);

impl BrokenInvoices {
    async fn of(db: &DatabaseConnection, user: i64) -> Self {
        let name = format!("regression_invoice_user_{user}");
        db.execute_unprepared(&format!(
            "CREATE TRIGGER `{name}` BEFORE INSERT ON Invoices FOR EACH ROW BEGIN \
             IF NEW.user_id = {user} THEN \
             SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'regression invoice failure'; \
             END IF; END"
        ))
        .await
        .unwrap();
        Self(name)
    }

    async fn repair(self, db: &DatabaseConnection) {
        db.execute_unprepared(&format!("DROP TRIGGER `{}`", self.0))
            .await
            .unwrap();
    }
}

async fn the_order(db: &DatabaseConnection, order: i64) -> orders::Model {
    orders::Entity::find_by_id(order)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

async fn invoice_count(db: &DatabaseConnection, order: i64) -> i64 {
    count(
        db,
        "SELECT COUNT(*) AS n FROM Invoices WHERE order_id = ?",
        order,
    )
    .await
}

async fn waiting_invoice_job(db: &DatabaseConnection, order: i64) -> i64 {
    count(
        db,
        "SELECT CAST(COALESCE(MAX(event_id), 0) AS SIGNED) AS n FROM OutboxEvents \
         WHERE event_type = 'InvoiceRequested' AND status = 'pending' AND aggregate_id = ?",
        order,
    )
    .await
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege"]
async fn m26_a_failed_invoice_does_not_undo_a_payment_and_is_made_later() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let _mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    let f = payment_fixture(&db).await;
    let broken = BrokenInvoices::of(&db, f.user).await;
    let key = format!("m26_{}", f.order);
    let answer = ingest(&db, webhook_request(capture_body(&f), &key)).await;
    // The job runs, and fails, while invoices are broken.
    let first_run = process_pending_outbox_events(&db, 20).await;
    let job = waiting_invoice_job(&db, f.order).await;
    broken.repair(&db).await;
    assert_event_processed(answer.unwrap());
    first_run.unwrap();

    use core_db_entities::entity::sea_orm_active_enums::PaymentStatus;
    let paid = the_order(&db, f.order).await;
    assert_eq!(paid.payment_status, Some(PaymentStatus::Captured));
    assert_eq!(invoice_count(&db, f.order).await, 0);
    assert_ne!(job, 0, "the invoice must be tried again");

    last_tried(&db, job, 10).await;
    process_pending_outbox_events(&db, 20).await.unwrap();
    assert_eq!(invoice_count(&db, f.order).await, 1);
    empty_outbox(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege"]
async fn m26_a_failed_invoice_does_not_stop_an_order() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut fixture, variant) = checkout_fixture(&db).await;
    let broken = BrokenInvoices::of(&db, fixture.user_id).await;
    let by_admin = place_admin(&db, admin_order(&fixture, &[(variant, 1, 1000)]), None).await;
    fixture.payment_mode = Some("cod".into());
    let cash = checkout(&db, fixture, &uuid::Uuid::new_v4().to_string()).await;
    broken.repair(&db).await;
    for order in [by_admin.unwrap(), cash.unwrap()] {
        assert_ne!(waiting_invoice_job(&db, order).await, 0);
    }
    empty_outbox(&db).await;
}

/// "Download invoice" is only shown for an order that is linked to its invoice.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m26_the_order_is_linked_to_its_invoice() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let _mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    let f = paid_fixture(&db).await;
    process_pending_outbox_events(&db, 20).await.unwrap();
    let invoice = invoices::Entity::find()
        .filter(invoices::Column::OrderId.eq(f.order))
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    let order = the_order(&db, f.order).await;
    assert_eq!(order.invoice_id, Some(invoice.invoice_id));
    assert_eq!(order.invoice_number, Some(invoice.invoice_number));
    assert_eq!(order.invoice_storage_path, Some(invoice.storage_path));
    empty_outbox(&db).await;
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege"]
async fn m26_an_admin_is_told_about_an_invoice_that_fails_for_a_day() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let _mailbox = Mailbox::start().await;
    empty_outbox(&db).await;
    let f = paid_fixture(&db).await;
    let broken = BrokenInvoices::of(&db, f.user).await;
    let job = waiting_invoice_job(&db, f.order).await;
    run_sql(
        &db,
        "UPDATE OutboxEvents SET created_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL 31 HOUR) \
         WHERE event_id = ?",
        vec![job.into()],
    )
    .await;
    last_tried(&db, job, 6 * 60 + 5).await;
    let run = process_pending_outbox_events(&db, 20).await;
    broken.repair(&db).await;
    run.unwrap();
    let told = notices(&db, "AdminOrderPush").await;
    assert_eq!(told.len(), 1);
    let told = told[0].to_string();
    assert!(told.contains("invoice"), "{told}");
    assert!(told.contains(&f.order.to_string()), "{told}");
    assert!(!told.contains("email could not"), "{told}");
    empty_outbox(&db).await;
}

// ---- An admin order that loses a database deadlock is tried again, like a customer's. ----

/// Ends the first `failures` orders of this customer the way MySQL ends a deadlock.
async fn with_deadlocks(
    db: &DatabaseConnection,
    fixture: &PlaceOrderRequest,
    variant: i64,
    failures: i64,
) -> Result<i64, tonic::Status> {
    let user = fixture.user_id;
    let name = format!("regression_deadlock_{user}");
    // The connection keeps the counter, so undoing the order does not reset it. Every try must
    // use that connection.
    let mut only_one = sea_orm::ConnectOptions::new(isolated_db_url());
    only_one.max_connections(1);
    let one_connection = Database::connect(only_one).await.unwrap();
    db.execute_unprepared(&format!(
        "CREATE TRIGGER `{name}` BEFORE INSERT ON Orders FOR EACH ROW BEGIN \
         IF NEW.UserID = {user} THEN \
         SET @deadlocks_{user} = COALESCE(@deadlocks_{user}, 0) + 1; \
         IF @deadlocks_{user} <= {failures} THEN \
         SIGNAL SQLSTATE '40001' SET MYSQL_ERRNO = 1213, \
         MESSAGE_TEXT = 'Deadlock found when trying to get lock; try restarting transaction'; \
         END IF; END IF; END"
    ))
    .await
    .unwrap();
    let key = uuid::Uuid::new_v4().to_string();
    let placed = place_admin(
        &one_connection,
        admin_order(fixture, &[(variant, 1, 1000)]),
        Some(&key),
    )
    .await;
    db.execute_unprepared(&format!("DROP TRIGGER `{name}`"))
        .await
        .unwrap();
    placed
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege"]
async fn an_admin_order_is_tried_again_after_a_deadlock() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    with_deadlocks(&db, &fixture, variant, 3).await.unwrap();
    assert_eq!(order_count(&db, fixture.user_id).await, 1);
    assert_eq!(stock(&db, variant).await, 4);
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege"]
async fn an_admin_order_is_not_tried_forever() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, variant) = checkout_fixture(&db).await;
    assert!(with_deadlocks(&db, &fixture, variant, 1000).await.is_err());
    assert_eq!(order_count(&db, fixture.user_id).await, 0);
    assert_eq!(stock(&db, variant).await, 5);
}

// ---- M39: revenue is the money that was really received and kept. ----

async fn revenue_between(db: &DatabaseConnection, start: i64, end: i64) -> i64 {
    use proto::proto::core::GetOrderStatsRequest;
    let txn = db.begin().await.unwrap();
    let stats = core_operations::handlers::orders::get_order_stats(
        &txn,
        Request::new(GetOrderStatsRequest {
            order_date_start: Some(start),
            order_date_end: Some(end),
        }),
    )
    .await
    .unwrap()
    .into_inner();
    txn.rollback().await.unwrap();
    stats.total_revenue_paise
}

/// Moves an order to a day that no other test uses.
async fn ordered_on(db: &DatabaseConnection, order: i64, day: i64) {
    run_sql(
        db,
        "UPDATE Orders SET OrderDate = FROM_UNIXTIME(?) WHERE OrderID = ?",
        vec![day.into(), order.into()],
    )
    .await;
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m39_revenue_counts_only_money_received_and_kept() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    // A random day between 2001 and 2014, so that a second run starts from nothing too.
    let day = 1_000_000_000 + i64::from(uuid::Uuid::new_v4().as_fields().0 % 400_000_000);
    let revenue = || revenue_between(&db, day - 1, day + 1);

    let unpaid = payment_fixture(&db).await;
    ordered_on(&db, unpaid.order, day).await;
    assert_eq!(revenue().await, 0, "not paid");

    let paid = paid_fixture(&db).await;
    ordered_on(&db, paid.order, day).await;
    assert_eq!(revenue().await, 1000, "paid online");

    refund_event(&db, &paid, &format!("rfnd_p{}", paid.order), 300, "pending").await;
    assert_eq!(revenue().await, 1000, "a refund that has not been paid out");
    refund_event(
        &db,
        &paid,
        &format!("rfnd_a{}", paid.order),
        400,
        "processed",
    )
    .await;
    assert_eq!(revenue().await, 600, "part of it refunded");

    let (mut fixture, _) = checkout_fixture(&db).await;
    fixture.payment_mode = Some("cod".into());
    let cash = checkout(&db, fixture, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    ordered_on(&db, cash, day).await;
    assert_eq!(revenue().await, 600, "cash that nobody has handed over yet");
    let total = the_order(&db, cash).await.grand_total_minor;
    run_sql(
        &db,
        "UPDATE Orders SET fulfillment_status = 'delivered' WHERE OrderID = ?",
        vec![cash.into()],
    )
    .await;
    assert_eq!(revenue().await, 600 + total, "cash handed over at the door");
}

// ---- M44: a customer saving their profile must not undo what an admin just did. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m44_saving_a_profile_keeps_a_suspension_made_meanwhile() {
    use core_operations::handlers::users::{set_user_status, update_user};
    use proto::proto::core::{SetUserStatusRequest, UpdateUserRequest};
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, _) = checkout_fixture(&db).await;
    let user_id = fixture.user_id;
    let set_status = |status: &'static str| {
        let db = db.clone();
        async move {
            let txn = db.begin().await.unwrap();
            let request = SetUserStatusRequest {
                user_id,
                status: status.into(),
            };
            let changed = set_user_status(&txn, Request::new(request)).await.unwrap();
            txn.commit().await.unwrap();
            changed.into_inner().items[0].user_status_id
        }
    };
    set_status("active").await;

    // The save starts, and has seen the account as it was before the suspension.
    let saving = db.begin().await.unwrap();
    saving
        .query_all_raw(Statement::from_string(
            sea_orm::DbBackend::MySql,
            "SELECT UserID FROM Users LIMIT 1",
        ))
        .await
        .unwrap();
    let suspended = set_status("suspended").await;
    let phone = format!("9{user_id:09}");
    run_sql(
        &db,
        "UPDATE Users SET phone = ? WHERE UserID = ?",
        vec![phone.clone().into(), user_id.into()],
    )
    .await;
    let answer = update_user(
        &saving,
        Request::new(UpdateUserRequest {
            user_id,
            first_name: Some("Asha".into()),
            last_name: Some("Rao".into()),
            ..Default::default()
        }),
    )
    .await
    .unwrap()
    .into_inner();
    saving.commit().await.unwrap();

    let user = core_db_entities::entity::users::Entity::find_by_id(user_id)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(user.user_status_id, suspended);
    assert_eq!(user.phone, Some(phone));
    assert_eq!(user.full_name.as_deref(), Some("Asha Rao"));
    assert_eq!(answer.items[0].user_status.as_deref(), Some("suspended"));
}
