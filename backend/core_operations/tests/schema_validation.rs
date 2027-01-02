//! Schema bootstrap validation tests.

use core_operations::schema_guard::{
    validate_required_schema, validate_required_tables_from_found, REQUIRED_TABLES,
};
use sea_orm::Database;
mod integration_common;
use integration_common::test_db_url;

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn fresh_bootstrap_validation_passes_with_required_tables() {
    let db = Database::connect(&test_db_url())
        .await
        .expect("database connection should succeed for schema validation test");
    validate_required_schema(&db)
        .await
        .expect("required migration tables must exist after bootstrap");
}

#[test]
fn missing_required_table_is_a_hard_failure() {
    let found = REQUIRED_TABLES
        .iter()
        .copied()
        .filter(|name| *name != "ReturnRequestItems")
        .collect::<Vec<_>>();
    let err =
        validate_required_tables_from_found(found).expect_err("missing required table must fail");
    assert!(err.contains("ReturnRequestItems"));
}

/// The SQL that start-services applies to the test copy.
async fn anonymise(txn: &sea_orm::DatabaseTransaction) {
    use sea_orm::ConnectionTrait;
    let sql = include_str!("../../database/anonymise_test_copy.sql")
        .lines()
        .filter(|line| !line.starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for statement in sql.split(';').filter(|s| !s.trim().is_empty()) {
        txn.execute_unprepared(statement).await.expect(statement);
    }
}

/// R5: core's background jobs would act on these if it ran on the test copy.
#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn the_test_copy_has_no_waiting_bookings_cancellations_or_refunds() {
    use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait};

    let db = Database::connect(&test_db_url()).await.expect("connect");
    let txn = db.begin().await.expect("begin");
    let tag = uuid::Uuid::new_v4().simple().to_string();
    for sql in [
        format!(
            "INSERT INTO Users (Username, auth_provider, google_sub, Email, FullName) \
             VALUES ('{tag}', 'google', '{tag}', '{tag}@example.com', '{tag}')"
        ),
        "SET @user = LAST_INSERT_ID()".to_owned(),
        "INSERT INTO ShippingAddresses (UserID, Country, StateRegion, City, PostalCode, Road) \
         VALUES (@user, 'IN', 'WB', 'Kolkata', '700001', 'real')"
            .to_owned(),
        format!(
            "INSERT INTO Orders (UserID, ShippingAddressID, PublicOrderRef, StatusID, \
             subtotal_minor, grand_total_minor) \
             SELECT @user, LAST_INSERT_ID(), '{tag}', MIN(StatusID), 100, 100 FROM OrderStatus"
        ),
        "SET @order = LAST_INSERT_ID()".to_owned(),
    ] {
        txn.execute_unprepared(&sql).await.expect(&sql);
    }
    for state in [
        "booking_pending",
        "booking_failed",
        "booking_claimed",
        "booking_persist_pending",
        "booking_in_progress",
        "cancel_pending_logistics",
        "cancel_claimed",
        "cancel_in_progress",
        "cancel_requested",
        "cancel_persist_pending",
        "cancelled",
    ] {
        txn.execute_unprepared(&format!(
            "INSERT INTO Shipments (order_id, logistics_status) VALUES (@order, '{state}')"
        ))
        .await
        .expect(state);
    }
    for state in ["pending_external", "submitting", "submitted", "processed"] {
        txn.execute_unprepared(&format!(
            "INSERT INTO RefundAttempts (order_id, amount_requested_paise, \
             amount_sent_to_gateway_paise, status, idempotency_key) \
             VALUES (@order, 100, 100, '{state}', '{tag}{state}')"
        ))
        .await
        .expect(state);
    }

    anonymise(&txn).await;

    for (rows, expected) in [
        (
            "Orders WHERE fulfillment_status = 'not_created' AND COALESCE(earliest_booking_at, \
             cancel_window_ends_at, created_at) < DATE_ADD(UTC_TIMESTAMP(), INTERVAL 1 YEAR)",
            0,
        ),
        (
            "Shipments WHERE logistics_status LIKE 'booking\\_%' \
             OR logistics_status LIKE 'cancel\\_%'",
            0,
        ),
        (
            "RefundAttempts WHERE status IN ('pending_external', 'submitting', 'submitted')",
            0,
        ),
        // What is already finished stays as it was.
        (
            "Shipments WHERE order_id = @order AND logistics_status = 'cancelled'",
            1,
        ),
        (
            "RefundAttempts WHERE order_id = @order AND status = 'processed'",
            1,
        ),
    ] {
        let sql = format!("SELECT COUNT(*) AS n FROM {rows}");
        let row = txn
            .query_one_raw(Statement::from_string(DbBackend::MySql, sql))
            .await
            .expect(rows)
            .expect("count");
        assert_eq!(row.try_get::<i64>("", "n").unwrap(), expected, "{rows}");
    }
    txn.rollback().await.expect("rollback");
}

/// H29: runs the SQL that start-services applies to the test copy, then rolls it back.
#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn the_test_copy_keeps_no_customers_and_no_unsent_messages() {
    use sea_orm::{ConnectionTrait, DbBackend, Statement, TransactionTrait};

    let db = Database::connect(&test_db_url()).await.expect("connect");
    let txn = db.begin().await.expect("begin");
    let tag = uuid::Uuid::new_v4().simple().to_string();
    for sql in [
        format!(
            "INSERT INTO Users (Username, auth_provider, google_sub, Email, FullName, first_name, Phone, Address) \
             VALUES ('real{tag}', 'google', 'real{tag}', 'real{tag}@example.com', 'real{tag}', 'real{tag}', '12345', 'real{tag}')"
        ),
        "INSERT INTO ShippingAddresses (UserID, Country, StateRegion, City, PostalCode, Road, RecipientName, PhoneNumber) \
         VALUES (LAST_INSERT_ID(), 'IN', 'WB', 'Kolkata', '700001', 'real', 'real', '12345')"
            .to_owned(),
        format!("INSERT INTO NewsletterSubscribers (Email) VALUES ('real{tag}@example.com')"),
        "INSERT INTO OutboxEvents (event_type, aggregate_type, aggregate_id, payload, status) \
         VALUES ('OrderPlaced', 'order', '1', JSON_OBJECT('to', 'real'), 'pending')"
            .to_owned(),
    ] {
        txn.execute_unprepared(&sql).await.expect("seed");
    }

    anonymise(&txn).await;

    for leftover in [
        "Users WHERE Email NOT LIKE '%@example.invalid' OR Username <> CONCAT('user', UserID) \
         OR google_sub LIKE 'real%' OR Phone IS NOT NULL OR Address IS NOT NULL \
         OR first_name IS NOT NULL OR FullName NOT LIKE 'Test Customer %'",
        "ShippingAddresses WHERE RecipientName <> 'Test Customer' OR PhoneNumber <> '9000000000' \
         OR Road <> 'Test Road'",
        "NewsletterSubscribers WHERE Email NOT LIKE '%@example.invalid'",
        "Invoices WHERE pdf_blob <> '' OR snapshot_json->>'$.customer_email' NOT LIKE '%@example.invalid'",
        "OutboxEvents",
        "Sessions",
    ] {
        let sql = format!("SELECT COUNT(*) AS n FROM {leftover}");
        let row = txn
            .query_one_raw(Statement::from_string(DbBackend::MySql, sql))
            .await
            .expect(leftover)
            .expect("count");
        assert_eq!(row.try_get::<i64>("", "n").unwrap(), 0, "{leftover}");
    }
    txn.rollback().await.expect("rollback");
}
