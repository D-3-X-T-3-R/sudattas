use core_db_entities::entity::schema_migrations;
use sea_orm::{ConnectionTrait, DbBackend, EntityTrait, QuerySelect, Statement};
use std::collections::BTreeSet;

pub const REQUIRED_TABLES: &[&str] = &[
    "RefundAttempts",
    "ReturnRequests",
    "ReturnRequestItems",
    "OrderInventoryRestores",
    "OrderInventoryRestoreItems",
    "Invoices",
    "ExchangeRequests",
    "SchemaMigrations",
];

/// Every file in `database/migrations`, oldest first. Add a new one here in the same change.
pub const REQUIRED_MIGRATIONS: &[&str] = &[
    "2026-04-04_add_shippingaddresses_isdefault.sql",
    "2026-04-05_seed_admin_roles.sql",
    "2026-04-08_shipments_granular_shiprocket_status.sql",
    "2026-04-09_add_shippingaddresses_recipient_name.sql",
    "2026-04-10_add_shippingaddresses_phone_number.sql",
    "2026-04-12_shipments_rename_status_to_shipment_status.sql",
    "2026-04-13_coupon_redemption_and_payment_intent_invariants.sql",
    "2026-04-13_shiprocket_fulfillment_workflow.sql",
    "2026-04-16_orders_public_order_ref.sql",
    "2026-04-18_cancellation_refund_saga.sql",
    "2026-04-19_orderdetails_item_status.sql",
    "2026-04-19_partial_order_cancellation.sql",
    "2026-04-19_phase1_pricing_snapshots.sql",
    "2026-04-21_order_fulfillment_timestamps.sql",
    "2026-04-21_orderdetails_remove_stale_status.sql",
    "2026-04-25_inventory_variant_unique.sql",
    "2026-04-26_order_invoices.sql",
    "2026-04-26_prepaid_post_delivery_returns.sql",
    "2026-07-05_user_profile_fields.sql",
    "2026-07-13_invoices_fk_restrict_not_cascade.sql",
    "2026-07-13_refund_attempts_max_retries.sql",
    "2026-08-30_newsletter_campaigns.sql",
    "2026-09-05_category_scoped_exchanges.sql",
    "2026-09-06_product_seo_fields.sql",
    "2026-09-12_app_settings.sql",
    "2026-09-12_exchange_reverse_pickup.sql",
    "2026-09-12_shipping_address_soft_delete.sql",
    "2026-11-06_commerce_transaction_guards.sql",
    "2026-12-20_business_settings.sql",
    "2026-12-20_catalog_names.sql",
    "2026-12-20_category_sizes.sql",
    "2026-12-24_product_cost_price.sql",
    "2026-12-25_multiple_product_occasions.sql",
    "2026-12-31_coupon_max_discount.sql",
    "2026-12-31_coupon_who_can_use.sql",
    "2027-01-02_lookup_indexes.sql",
    "2027-01-02_product_max_per_order.sql",
    "2027-01-02_stock_not_negative.sql",
    "2027-01-02_user_roles_unique.sql",
    "2027-01-02_wishlist_unique.sql",
];

fn normalize_table_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn camel_to_snake(name: &str) -> String {
    let mut output = String::with_capacity(name.len() + 4);
    for (index, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if index > 0 {
                output.push('_');
            }
            output.push(ch.to_ascii_lowercase());
        } else {
            output.push(ch.to_ascii_lowercase());
        }
    }
    output
}

fn table_name_candidates(required_name: &str) -> Vec<String> {
    let mut names = BTreeSet::new();
    let trimmed = required_name.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    names.insert(trimmed.to_string());
    names.insert(trimmed.to_ascii_lowercase());
    names.insert(camel_to_snake(trimmed));
    names.into_iter().collect()
}

pub fn validate_required_tables_from_found<I, S>(found_tables: I) -> Result<(), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let found: BTreeSet<String> = found_tables
        .into_iter()
        .map(|name| normalize_table_name(name.as_ref()))
        .filter(|name| !name.is_empty())
        .collect();

    let missing: Vec<&str> = REQUIRED_TABLES
        .iter()
        .copied()
        .filter(|table| !found.contains(&normalize_table_name(table)))
        .collect();

    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Missing required database table(s): {}. Run migrations before startup.",
            missing.join(", ")
        ))
    }
}

fn is_missing_table_error(error_message: &str) -> bool {
    let lower = error_message.to_ascii_lowercase();
    lower.contains("1146")
        || lower.contains("unknown table")
        || lower.contains("doesn't exist")
        || lower.contains("does not exist")
}

async fn table_exists<C: ConnectionTrait>(db: &C, table_name: &str) -> Result<bool, String> {
    let sql = format!("SELECT 1 FROM `{}` LIMIT 1", table_name.replace('`', "``"));
    match db
        .query_all_raw(Statement::from_string(DbBackend::MySql, sql))
        .await
    {
        Ok(_) => Ok(true),
        Err(err) => {
            let message = err.to_string();
            if is_missing_table_error(&message) {
                Ok(false)
            } else {
                Err(format!(
                    "Required table validation query failed for '{table_name}': {message}"
                ))
            }
        }
    }
}

pub async fn validate_required_schema<C: ConnectionTrait>(db: &C) -> Result<(), String> {
    let mut missing = Vec::new();
    for required in REQUIRED_TABLES.iter().copied() {
        let mut found = false;
        for candidate in table_name_candidates(required) {
            if table_exists(db, &candidate).await? {
                found = true;
                break;
            }
        }
        if !found {
            missing.push(required);
        }
    }

    if !missing.is_empty() {
        return Err(format!(
            "Missing required database table(s): {}. Run migrations before startup.",
            missing.join(", ")
        ));
    }
    validate_migrations(db).await
}

/// Refuses a database that is older than this program. A newer one is fine, so that going back
/// one version still starts.
async fn validate_migrations<C: ConnectionTrait>(db: &C) -> Result<(), String> {
    let applied: BTreeSet<String> = schema_migrations::Entity::find()
        .select_only()
        .column(schema_migrations::Column::FileName)
        .into_tuple()
        .all(db)
        .await
        .map_err(|err| format!("Could not read which migrations were applied: {err}"))?
        .into_iter()
        .collect();
    let missing: Vec<&str> = REQUIRED_MIGRATIONS
        .iter()
        .copied()
        .filter(|name| !applied.contains(*name))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "The database is older than this version. Missing migration(s): {}. Run migrations before startup.",
        missing.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_required_tables_accepts_full_schema() {
        let found = REQUIRED_TABLES
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        assert!(validate_required_tables_from_found(found).is_ok());
    }

    #[test]
    fn validate_required_tables_accepts_snake_case_forms() {
        let found = vec![
            "refund_attempts".to_string(),
            "return_requests".to_string(),
            "return_request_items".to_string(),
            "order_inventory_restores".to_string(),
            "order_inventory_restore_items".to_string(),
            "invoices".to_string(),
            "exchange_requests".to_string(),
            "schema_migrations".to_string(),
        ];
        assert!(validate_required_tables_from_found(found).is_ok());
    }

    #[test]
    fn validate_required_tables_reports_missing_tables() {
        let found = vec![
            "RefundAttempts".to_string(),
            "ReturnRequests".to_string(),
            "ReturnRequestItems".to_string(),
            "OrderInventoryRestores".to_string(),
        ];
        let err = validate_required_tables_from_found(found).expect_err("expected missing table");
        assert!(err.contains("OrderInventoryRestoreItems"));
        assert!(err.contains("Invoices"));
        assert!(err.contains("SchemaMigrations"));
    }

    #[test]
    fn table_name_candidates_include_snake_case() {
        let names = table_name_candidates("OrderInventoryRestoreItems");
        assert!(names.contains(&"OrderInventoryRestoreItems".to_string()));
        assert!(names.contains(&"order_inventory_restore_items".to_string()));
    }
}
