//! Puts the items of an unpaid order back into the customer's bag when that order is cancelled.
//! Placing an order empties the bag, so without this an abandoned payment loses the selection.
use crate::handlers::db_errors::map_db_error_to_status as db_err;
use core_db_entities::entity::orders;
use core_db_entities::entity::sea_orm_active_enums::PaymentStatus;
use sea_orm::{ConnectionTrait, DatabaseTransaction, DbBackend, Statement};
use tonic::Status;

/// True only when no money can have moved: a prepaid order still awaiting payment, with no intent
/// that was signed by the browser, captured, or sent to review. Call with the order row locked.
pub async fn is_unpaid_prepaid_order(
    txn: &DatabaseTransaction,
    order: &orders::Model,
    status_name: &str,
) -> Result<bool, Status> {
    let awaiting_payment = matches!(
        status_name.to_ascii_lowercase().as_str(),
        "pending" | "active_sale" | "partially_cancelled"
    );
    let is_cod = order
        .payment_method
        .as_deref()
        .is_some_and(|method| method.trim().eq_ignore_ascii_case("cod"));
    if !awaiting_payment
        || is_cod
        || !matches!(order.payment_status, None | Some(PaymentStatus::Pending))
    {
        return Ok(false);
    }
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT COUNT(*) AS total,
                      COUNT(CASE WHEN status NOT IN ('pending', 'failed') THEN 1 END) AS touched
               FROM PaymentIntents
               WHERE order_id = ?"#,
            [order.order_id.into()],
        ))
        .await
        .map_err(db_err)?
        .ok_or_else(|| Status::internal("Payment intent count returned no row"))?;
    let total: i64 = row
        .try_get("", "total")
        .map_err(|e| Status::internal(e.to_string()))?;
    let touched: i64 = row
        .try_get("", "touched")
        .map_err(|e| Status::internal(e.to_string()))?;
    // Orders placed by an admin have no intent and were never in this customer's bag.
    Ok(total > 0 && touched == 0)
}

/// Call before the lines are marked cancelled: only lines still active go back. If the customer
/// has already re-added an item, the larger quantity wins instead of the two being summed.
pub async fn return_active_items_to_cart(
    txn: &DatabaseTransaction,
    order: &orders::Model,
) -> Result<(), Status> {
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"INSERT INTO Cart (UserID, VariantID, Quantity)
           SELECT returned.UserID, returned.VariantID, returned.qty
           FROM (
               SELECT o.UserID, d.VariantID, SUM(d.Quantity) AS qty
               FROM OrderDetails d
               JOIN Orders o ON o.OrderID = d.OrderID
               WHERE d.OrderID = ? AND d.item_status = 'active'
               GROUP BY o.UserID, d.VariantID
           ) AS returned
           ON DUPLICATE KEY UPDATE Quantity = GREATEST(Cart.Quantity, returned.qty)"#,
        [order.order_id.into()],
    ))
    .await
    .map_err(db_err)?;
    Ok(())
}
