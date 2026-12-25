use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::products;
use proto::proto::core::AdminProductCost;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use tonic::Status;

pub fn required_cost(value: Option<i64>) -> Result<i32, &'static str> {
    let cost = value.ok_or("Cost price is required")?;
    i32::try_from(cost)
        .ok()
        .filter(|cost| *cost >= 0)
        .ok_or("Cost price must be non-negative and within the supported maximum")
}

/// Kept separate from public product responses so costs cannot leak through catalog queries.
pub async fn get_admin_product_costs<C: ConnectionTrait>(
    db: &C,
    ids: Vec<i64>,
) -> Result<Vec<AdminProductCost>, Status> {
    if ids.len() > 500 || ids.iter().any(|id| *id <= 0) {
        return Err(Status::invalid_argument(
            "Provide up to 500 valid product IDs",
        ));
    }
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let rows = products::Entity::find()
        .filter(products::Column::ProductId.is_in(ids))
        .all(db)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(rows
        .into_iter()
        .map(|row| AdminProductCost {
            product_id: row.product_id,
            cost_price_paise: i64::from(row.cost_price_paise),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_cost_and_accepts_zero() {
        assert!(required_cost(None).is_err());
        assert_eq!(required_cost(Some(0)).unwrap(), 0);
        assert_eq!(required_cost(Some(55000)).unwrap(), 55000);
    }
    #[test]
    fn rejects_negative_and_overflowing_costs() {
        assert!(required_cost(Some(-1)).is_err());
        assert!(required_cost(Some(i64::from(i32::MAX) + 1)).is_err());
    }
}
