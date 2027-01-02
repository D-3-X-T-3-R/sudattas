//! Product status code<->id lookups, mirroring order_state_machine's get_status_id/get_status_name
//! for orders. Exists so callers never need to hardcode a ProductStatuses row id (1=draft,
//! 2=active, 3=archived today) — that mapping is seed data, not a compile-time constant, and
//! could legitimately differ across environments or after a re-seed.

use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::product_statuses;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseTransaction, DbBackend, EntityTrait, QueryFilter,
    Statement,
};
use std::collections::HashSet;

/// Which of these variants belong to a draft or archived product, so that customers may not see or
/// buy them.
pub async fn withheld_variants(
    txn: &DatabaseTransaction,
    variant_ids: &[i64],
) -> Result<HashSet<i64>, tonic::Status> {
    if variant_ids.is_empty() {
        return Ok(HashSet::new());
    }
    let marks = vec!["?"; variant_ids.len()].join(",");
    txn.query_all_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        format!(
            "SELECT v.VariantID FROM ProductVariants v \
             JOIN Products p ON p.ProductID = v.ProductID \
             JOIN ProductStatuses s ON s.id = p.product_status_id \
             WHERE s.code <> 'active' AND v.VariantID IN ({marks})"
        ),
        variant_ids.iter().map(|id| (*id).into()),
    ))
    .await
    .map_err(map_db_error_to_status)?
    .iter()
    .map(|row| row.try_get("", "VariantID"))
    .collect::<Result<_, _>>()
    .map_err(map_db_error_to_status)
}

/// Look up a ProductStatuses id by its code (e.g. "active", "draft", "archived").
pub async fn get_status_id(
    txn: &DatabaseTransaction,
    code: &str,
) -> Result<Option<i64>, tonic::Status> {
    let row = product_statuses::Entity::find()
        .filter(product_statuses::Column::Code.eq(code))
        .one(txn)
        .await
        .map_err(|e| tonic::Status::internal(e.to_string()))?;
    Ok(row.map(|r| r.id))
}
