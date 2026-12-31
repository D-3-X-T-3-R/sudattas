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

    let anonymise = include_str!("../../database/anonymise_test_copy.sql")
        .lines()
        .filter(|line| !line.starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for statement in anonymise.split(';').filter(|s| !s.trim().is_empty()) {
        txn.execute_unprepared(statement).await.expect(statement);
    }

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
            .query_one(Statement::from_string(DbBackend::MySql, sql))
            .await
            .expect(leftover)
            .expect("count");
        assert_eq!(row.try_get::<i64>("", "n").unwrap(), 0, "{leftover}");
    }
    txn.rollback().await.expect("rollback");
}
