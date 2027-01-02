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

/// M59: without its newest tables the service started, and then checkout and refunds failed.
#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn a_database_without_the_newest_migration_is_refused() {
    use sea_orm::{ConnectionTrait, TransactionTrait};

    let db = Database::connect(&test_db_url()).await.expect("connect");
    let txn = db.begin().await.expect("begin");
    let (newest, _) = migrations().pop().unwrap();
    txn.execute_unprepared(&format!(
        "DELETE FROM schema_migrations WHERE file_name = '{newest}'"
    ))
    .await
    .expect("delete");
    let error = validate_required_schema(&txn)
        .await
        .expect_err("a migration is missing");
    assert!(error.contains(&newest), "{error}");
    txn.rollback().await.expect("rollback");
}

#[test]
fn the_program_knows_every_migration() {
    let files: Vec<String> = migrations().into_iter().map(|(name, _)| name).collect();
    assert_eq!(
        core_operations::schema_guard::REQUIRED_MIGRATIONS,
        files,
        "list every file in database/migrations in schema_guard.rs"
    );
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

/// The SQL that start-dev applies to the test copy.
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

/// H29: runs the SQL that start-dev applies to the test copy, then rolls it back.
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

/// Every migration, oldest first.
fn migrations() -> Vec<(String, String)> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../database/migrations");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "sql"))
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

/// M57: a migration that stops before it is recorded is run again from the start, and adding a
/// column that is already there fails. Inside a quoted string, it has been checked first.
#[test]
fn migrations_look_before_they_add_a_column() {
    for (name, sql) in migrations() {
        let code: String = sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        let unquoted: String = code.split('\'').step_by(2).collect();
        for statement in unquoted.to_uppercase().split(';') {
            assert!(
                !(statement.contains("ALTER TABLE") && statement.contains("ADD ")),
                "{name} cannot be run twice: {}",
                statement.trim()
            );
        }
    }
}

/// Each undo file has the name of its migration. Older migrations have none.
#[test]
fn new_migrations_can_be_undone() {
    let undo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../database/rollbacks");
    let mut checked = 0;
    for (name, _) in migrations() {
        if name.as_str() >= "2027-01-02" {
            assert!(undo.join(&name).is_file(), "database/rollbacks/{name}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn migrations_can_be_run_again_after_a_failure() {
    use sea_orm::{ConnectionTrait, TransactionTrait};

    let db = Database::connect(&test_db_url()).await.expect("connect");
    for (name, sql) in migrations() {
        // The ones that had no check. They only change tables when something is missing.
        if ![
            "2026-09-05_category_scoped_exchanges.sql",
            "2026-09-06_product_seo_fields.sql",
            "2026-09-12_exchange_reverse_pickup.sql",
            "2026-09-12_shipping_address_soft_delete.sql",
            "2026-12-20_category_sizes.sql",
        ]
        .contains(&name.as_str())
        {
            continue;
        }
        let txn = db.begin().await.expect("begin");
        txn.execute_unprepared(&sql)
            .await
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        txn.rollback().await.expect("rollback");
    }
}

/// Writes `to` wherever the SQL names the table `from`.
fn with_table(sql: &str, from: &str, to: &str) -> String {
    let in_name = |c: char| c.is_alphanumeric() || c == '_';
    sql.split_inclusive(|c| !in_name(c))
        .map(
            |part| match part.trim_end_matches(|c| !in_name(c)) == from {
                true => part.replacen(from, to, 1),
                false => part.to_string(),
            },
        )
        .collect()
}

/// The cleanup runs on copies of the tables, because the real ones no longer accept duplicates.
#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL and migrated schema"]
async fn the_cleanup_before_a_unique_rule_leaves_one_of_each() {
    use sea_orm::{ConnectionTrait, DbBackend, Statement};

    let db = Database::connect(&test_db_url()).await.expect("connect");
    let (wishlist, roles, users) = (
        "zz_cleanup_wishlist",
        "zz_cleanup_roles",
        "zz_cleanup_users",
    );
    let drop_copies = format!("DROP TABLE IF EXISTS {wishlist}, {roles}, {users}");
    let run = |sql: String| {
        let db = db.clone();
        async move {
            db.execute_unprepared(&sql)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        }
    };
    let cleanup = |file: &str| {
        let (_, sql) = migrations()
            .into_iter()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is missing"));
        let sql = sql.split("SET @").next().unwrap_or_default().to_string();
        let sql = with_table(&sql, "Wishlist", wishlist);
        with_table(&with_table(&sql, "UserRoles", roles), "Users", users)
    };

    run(drop_copies.clone()).await;
    for (copy, original) in [(wishlist, "Wishlist"), (roles, "UserRoles")] {
        run(format!("CREATE TABLE {copy} LIKE {original}")).await;
    }
    run(format!(
        "CREATE TABLE {users} (UserID BIGINT, role_id BIGINT)"
    ))
    .await;
    run(format!(
        "ALTER TABLE {wishlist} DROP INDEX uq_wishlist_user_product"
    ))
    .await;
    run(format!("ALTER TABLE {roles} DROP INDEX uq_user_roles_name")).await;
    run(format!(
        "INSERT INTO {wishlist} (WishlistID, UserID, ProductID) \
         VALUES (1, 7, 9), (2, 7, 9), (3, 7, 9), (4, 7, 9), (5, 7, 10), (6, 8, 9)"
    ))
    .await;
    run(format!(
        "INSERT INTO {roles} (RoleID, RoleName) \
         VALUES (1, 'admin'), (2, 'admin'), (3, 'customer'), (4, 'admin'), (5, 'admin')"
    ))
    .await;
    run(format!(
        "INSERT INTO {users} VALUES (1, 1), (2, 2), (3, 3), (4, 5)"
    ))
    .await;

    run(cleanup("2027-01-02_wishlist_unique.sql")).await;
    run(cleanup("2027-01-02_user_roles_unique.sql")).await;

    let mut left = Vec::new();
    for sql in [
        format!("SELECT CAST(GROUP_CONCAT(WishlistID ORDER BY WishlistID) AS CHAR) AS v FROM {wishlist}"),
        format!("SELECT CAST(GROUP_CONCAT(RoleID ORDER BY RoleID) AS CHAR) AS v FROM {roles}"),
        format!("SELECT CAST(GROUP_CONCAT(role_id ORDER BY UserID) AS CHAR) AS v FROM {users}"),
    ] {
        let row = db
            .query_one_raw(Statement::from_string(DbBackend::MySql, sql))
            .await
            .expect("read the copy")
            .expect("one row");
        left.push(row.try_get::<String>("", "v").expect("list"));
    }
    run(drop_copies).await;
    assert_eq!(left, ["1,5,6", "1,3", "1,1,3,1"]);
}
