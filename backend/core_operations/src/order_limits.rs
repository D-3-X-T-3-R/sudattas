//! The most pieces of a product that one order may hold (`Products.max_per_order`), for sharing out
//! a small stock. All sizes and colours of the product count together. It is a rule for customers:
//! an admin may go over it knowingly, and it never applies to exchange replacements.

use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::cart;
use sea_orm::{ConnectionTrait, DatabaseTransaction, DbBackend, Statement, Value};
use std::collections::{BTreeMap, HashMap};
use tonic::Status;

const HIGHEST: i64 = 999;

/// What to save for a limit entered with a product. `None` keeps what is saved, and 0 means no limit.
#[allow(clippy::result_large_err)]
pub fn to_save(entered: Option<i64>) -> Result<Option<Option<i32>>, Status> {
    match entered {
        None => Ok(None),
        Some(0) => Ok(Some(None)),
        Some(limit) if (1..=HIGHEST).contains(&limit) => Ok(Some(Some(limit as i32))),
        Some(_) => Err(Status::invalid_argument(format!(
            "The maximum per order must be between 1 and {HIGHEST}"
        ))),
    }
}

struct Limit {
    product_id: i64,
    name: String,
    max: i64,
}

fn message(name: &str, max: i64) -> String {
    format!("{name} is limited to {max} per order")
}

/// The limits that apply to these variants. Variants without one are left out.
async fn limits(
    txn: &DatabaseTransaction,
    variant_ids: &[i64],
) -> Result<HashMap<i64, Limit>, Status> {
    if variant_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let marks = vec!["?"; variant_ids.len()].join(",");
    txn.query_all_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        format!(
            "SELECT v.VariantID, p.ProductID, p.Name, p.max_per_order FROM ProductVariants v \
             JOIN Products p ON p.ProductID = v.ProductID \
             WHERE p.max_per_order IS NOT NULL AND v.VariantID IN ({marks})"
        ),
        variant_ids.iter().map(|id| (*id).into()),
    ))
    .await
    .map_err(map_db_error_to_status)?
    .iter()
    .map(|row| {
        let limit = Limit {
            product_id: row.try_get("", "ProductID")?,
            name: row.try_get("", "Name")?,
            max: i64::from(row.try_get::<i32>("", "max_per_order")?),
        };
        Ok((row.try_get("", "VariantID")?, limit))
    })
    .collect::<Result<_, sea_orm::DbErr>>()
    .map_err(map_db_error_to_status)
}

/// Refuses an order with more of a product than its limit. Lines are (variant, quantity).
pub async fn check_order(txn: &DatabaseTransaction, lines: &[(i64, i64)]) -> Result<(), Status> {
    let variant_ids: Vec<i64> = lines.iter().map(|(variant, _)| *variant).collect();
    let limits = limits(txn, &variant_ids).await?;
    let mut totals: BTreeMap<i64, (i64, &Limit)> = BTreeMap::new();
    for (variant, quantity) in lines {
        if let Some(limit) = limits.get(variant) {
            let total = &mut totals.entry(limit.product_id).or_insert((0, limit)).0;
            *total = total.saturating_add(*quantity);
        }
    }
    let over: Vec<String> = totals
        .values()
        .filter(|(total, limit)| *total > limit.max)
        .map(|(_, limit)| message(&limit.name, limit.max))
        .collect();
    if over.is_empty() {
        Ok(())
    } else {
        Err(Status::failed_precondition(over.join(". ")))
    }
}

/// Refuses a change that puts more of a product in a bag than its limit. `replaced` is the line that
/// will hold `quantity` of the variant, if it exists. A bag that is above the limit already, because
/// the limit is newer, can still be reduced.
pub async fn check_bag(
    txn: &DatabaseTransaction,
    (user_id, session_id): (Option<i64>, Option<&str>),
    replaced: Option<&cart::Model>,
    variant_id: i64,
    quantity: i64,
) -> Result<(), Status> {
    let mut limits = limits(txn, &[variant_id]).await?;
    let Some(limit) = limits.remove(&variant_id) else {
        return Ok(());
    };
    let (owner, owner_id): (_, Value) = match (user_id, session_id) {
        (Some(id), _) => ("UserID", id.into()),
        (None, session) => ("session_id", session.map(str::to_owned).into()),
    };
    let sums = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            format!(
                "SELECT CAST(COALESCE(SUM(c.Quantity), 0) AS SIGNED) AS before_change, \
                 CAST(COALESCE(SUM(IF(c.CartID = ?, 0, c.Quantity)), 0) AS SIGNED) AS others \
                 FROM Cart c JOIN ProductVariants v ON v.VariantID = c.VariantID \
                 WHERE c.{owner} = ? AND v.ProductID = ?"
            ),
            [
                replaced.map_or(0, |line| line.cart_id).into(),
                owner_id,
                limit.product_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("the bag could not be added up"))?;
    let before: i64 = sums
        .try_get("", "before_change")
        .map_err(map_db_error_to_status)?;
    let others: i64 = sums.try_get("", "others").map_err(map_db_error_to_status)?;
    let after = others.saturating_add(quantity);
    if after > limit.max && after > before {
        return Err(Status::failed_precondition(message(&limit.name, limit.max)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_kept_removed_or_checked() {
        assert_eq!(to_save(None).unwrap(), None);
        assert_eq!(to_save(Some(0)).unwrap(), Some(None));
        assert_eq!(to_save(Some(1)).unwrap(), Some(Some(1)));
        assert_eq!(to_save(Some(HIGHEST)).unwrap(), Some(Some(999)));
        for wrong in [-1, HIGHEST + 1, i64::MAX] {
            assert_eq!(
                to_save(Some(wrong)).unwrap_err().code(),
                tonic::Code::InvalidArgument
            );
        }
    }
}
