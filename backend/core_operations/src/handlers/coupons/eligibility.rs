//! P1 Coupons & promotions: per-customer usage limit and allowlist/denylist scope checks.

use core_db_entities::entity::{
    coupon_redemptions, coupon_scope, coupons, sea_orm_active_enums::ScopeType,
};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseTransaction, DbBackend, EntityTrait, PaginatorTrait,
    QueryFilter, Statement,
};
use tonic::Status;

/// Cart line for scope check: product_id and its category_id (from Products.CategoryID).
#[derive(Clone, Debug)]
pub struct CartProduct {
    pub product_id: i64,
    pub category_id: Option<i64>,
}

/// Returns true if the user may use this coupon (per-customer limit not exceeded, counting their
/// orders still waiting for payment). If coupon has no max_uses_per_customer, returns true.
pub async fn check_per_customer_limit(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    user_id: i64,
) -> Result<bool, Status> {
    Ok(per_customer_rejection(txn, coupon_id, user_id)
        .await?
        .is_none())
}

/// Why the customer's own limit stops this coupon, worded for the customer. None means it doesn't.
async fn per_customer_rejection(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    user_id: i64,
) -> Result<Option<&'static str>, Status> {
    const USED: &str = "You have already used this coupon";
    let coupon = coupons::Entity::find_by_id(coupon_id)
        .one(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    let limit = match coupon {
        Some(c) => c.max_uses_per_customer,
        None => return Ok(Some(USED)),
    };

    let Some(limit) = limit else {
        return Ok(None);
    };

    let count = coupon_redemptions::Entity::find()
        .filter(coupon_redemptions::Column::CouponId.eq(coupon_id))
        .filter(coupon_redemptions::Column::UserId.eq(user_id))
        .count(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    let (used, limit) = (count as i64, i64::from(limit));
    if used >= limit {
        return Ok(Some(USED));
    }
    let held = held_uses(txn, coupon_id, Some(user_id)).await?;
    Ok((used + held >= limit).then_some(
        "You have an order with this coupon waiting for payment. Pay for it or cancel it in your profile first",
    ))
}

/// Uses held by orders placed with this coupon but not paid yet, for one account or for everyone.
/// Uses are only recorded at payment, so without these the last use could go to several orders.
/// A hold ends by itself when the order is cancelled or runs out.
async fn held_uses(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    user_id: Option<i64>,
) -> Result<i64, Status> {
    let internal = |e: sea_orm::DbErr| Status::internal(e.to_string());
    txn.query_one_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"SELECT COUNT(*) AS held
           FROM Orders o
           JOIN OrderStatus s ON s.StatusID = o.StatusID
           WHERE o.applied_coupon_id = ?
             AND o.UserID = COALESCE(?, o.UserID)
             AND s.StatusName IN ('active_sale', 'pending', 'partially_cancelled')
             AND COALESCE(o.payment_status, 'pending') <> 'captured'
             AND NOT EXISTS (SELECT 1 FROM CouponRedemptions r
                             WHERE r.coupon_id = o.applied_coupon_id AND r.order_id = o.OrderID)"#,
        [coupon_id.into(), user_id.into()],
    ))
    .await
    .map_err(internal)?
    .ok_or_else(|| Status::internal("held coupon count returned no row"))?
    .try_get("", "held")
    .map_err(internal)
}

/// True if the coupon's total uses are all taken, counting orders still waiting for payment.
pub async fn total_limit_reached(
    txn: &DatabaseTransaction,
    coupon: &coupons::Model,
) -> Result<bool, Status> {
    let Some(limit) = coupon.usage_limit else {
        return Ok(false);
    };
    let used = coupon.usage_count.unwrap_or(0);
    Ok(used >= limit
        || i64::from(used) + held_uses(txn, coupon.coupon_id, None).await? >= i64::from(limit))
}

/// An account's orders, as far as coupons care. One checkout is one order, however many items it
/// has, and an order whose every item was cancelled does not count at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CustomerOrders {
    pub placed: i64,
    /// Placed online but not paid yet; these are cancelled by themselves when the hold ends.
    pub awaiting_payment: i64,
    /// Reached the customer and not refunded in full.
    pub delivered: i64,
}

/// `lock` is for placing an order: it reads the latest committed orders.
pub async fn load_customer_orders(
    txn: &DatabaseTransaction,
    user_id: i64,
    lock: bool,
) -> Result<CustomerOrders, Status> {
    let internal = |e: sea_orm::DbErr| Status::internal(e.to_string());
    let (lock_items, lock_orders) = if lock {
        ("FOR SHARE", "FOR SHARE OF o")
    } else {
        ("", "")
    };
    // Delivery is recorded on the order by courier updates and on its status by the admin.
    let sql = format!(
        r#"SELECT CAST(COUNT(*) AS SIGNED) AS placed,
                  CAST(COALESCE(SUM(s.StatusName IN ('active_sale', 'pending')
                      AND COALESCE(o.payment_method, '') <> 'cod'), 0) AS SIGNED) AS awaiting_payment,
                  CAST(COALESCE(SUM((o.fulfillment_status = 'delivered' OR s.StatusName = 'delivered')
                      AND s.StatusName <> 'refunded'), 0) AS SIGNED) AS delivered
           FROM Orders o
           JOIN OrderStatus s ON s.StatusID = o.StatusID
           WHERE o.UserID = ?
             AND s.StatusName <> 'cancelled'
             AND EXISTS (SELECT 1 FROM OrderDetails d
                         WHERE d.OrderID = o.OrderID AND d.item_status <> 'cancelled' {lock_items})
           {lock_orders}"#
    );
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            sql,
            [user_id.into()],
        ))
        .await
        .map_err(internal)?
        .ok_or_else(|| Status::internal("customer order count returned no row"))?;
    Ok(CustomerOrders {
        placed: row.try_get("", "placed").map_err(internal)?,
        awaiting_payment: row.try_get("", "awaiting_payment").map_err(internal)?,
        delivered: row.try_get("", "delivered").map_err(internal)?,
    })
}

/// True if the coupon is only for some accounts, so their orders have to be looked at.
pub fn depends_on_customer_orders(coupon: &coupons::Model) -> bool {
    coupon.first_order_only != 0 || coupon.min_delivered_orders.is_some()
}

/// Why this account may not use the coupon, worded for the customer. None means it may.
pub fn customer_orders_rejection(
    coupon: &coupons::Model,
    orders: &CustomerOrders,
) -> Option<String> {
    if coupon.first_order_only != 0 && orders.placed > 0 {
        return Some(if orders.placed == orders.awaiting_payment {
            "This coupon is only for your first order, and you have an order waiting for payment. Pay for it or cancel it in your profile first".to_string()
        } else {
            "This coupon is only for your first order".to_string()
        });
    }
    let needed = i64::from(coupon.min_delivered_orders?);
    (orders.delivered < needed).then(|| {
        format!(
            "This coupon unlocks after {needed} delivered {}. You have {} so far",
            if needed == 1 { "order" } else { "orders" },
            orders.delivered
        )
    })
}

/// Everything about a coupon that depends on the account: uses per customer, first order only and
/// loyalty. Returns the reason it cannot be used, or None.
pub async fn coupon_rejection_for_customer(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    user_id: i64,
    placing_order: bool,
) -> Result<Option<String>, Status> {
    if placing_order {
        // Makes this account's checkouts take turns, so two at once cannot both be its first order
        // or both be the last allowed use. Must come before the transaction's first plain read.
        txn.query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "SELECT UserID FROM Users WHERE UserID = ? FOR UPDATE",
            [user_id.into()],
        ))
        .await
        .map_err(|e| Status::internal(e.to_string()))?;
    }
    if let Some(reason) = per_customer_rejection(txn, coupon_id, user_id).await? {
        return Ok(Some(reason.to_string()));
    }
    let coupon = coupons::Entity::find_by_id(coupon_id)
        .one(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .ok_or_else(|| Status::not_found("Coupon not found"))?;
    if !depends_on_customer_orders(&coupon) {
        return Ok(None);
    }
    let orders = load_customer_orders(txn, user_id, placing_order).await?;
    Ok(customer_orders_rejection(&coupon, &orders))
}

/// Returns true if the coupon is applicable to this cart (allowlist/denylist rules).
/// - No scope rows: coupon applies to any cart.
/// - Allowlist rows: cart must contain at least one product (or product in category) in the list.
/// - Denylist rows: cart must not contain any product (or product in category) in the list.
pub async fn check_coupon_scope(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    cart: &[CartProduct],
) -> Result<bool, Status> {
    let scope_rows = coupon_scope::Entity::find()
        .filter(coupon_scope::Column::CouponId.eq(coupon_id))
        .all(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    if scope_rows.is_empty() {
        return Ok(true);
    }

    let allow: Vec<_> = scope_rows.iter().filter(|r| r.is_allowlist == 1).collect();
    let deny: Vec<_> = scope_rows.iter().filter(|r| r.is_allowlist == 0).collect();

    for item in cart {
        for d in &deny {
            let matches = match d.scope_type {
                ScopeType::Product => item.product_id == d.scope_id,
                ScopeType::Category => item.category_id.map(|c| c == d.scope_id).unwrap_or(false),
            };
            if matches {
                return Ok(false);
            }
        }
    }

    if allow.is_empty() {
        return Ok(true);
    }

    let cart_matches_allow = cart.iter().any(|item| {
        allow.iter().any(|a| match a.scope_type {
            ScopeType::Product => item.product_id == a.scope_id,
            ScopeType::Category => item.category_id.map(|c| c == a.scope_id).unwrap_or(false),
        })
    });

    Ok(cart_matches_allow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_db_entities::entity::coupons;
    use core_db_entities::entity::sea_orm_active_enums::{CouponStatus, DiscountType};
    use sea_orm::{DatabaseBackend, MockDatabase, TransactionTrait};

    fn coupon(first_order_only: bool, min_delivered_orders: Option<i32>) -> coupons::Model {
        coupons::Model {
            coupon_id: 1,
            code: "X".to_string(),
            discount_type: DiscountType::Percentage,
            discount_value: 10,
            min_order_value_paise: None,
            max_discount_paise: None,
            usage_limit: None,
            usage_count: None,
            max_uses_per_customer: None,
            first_order_only: i8::from(first_order_only),
            min_delivered_orders,
            coupon_status: Some(CouponStatus::Active),
            starts_at: chrono::Utc::now(),
            ends_at: None,
            created_at: None,
        }
    }

    fn orders(placed: i64, awaiting_payment: i64, delivered: i64) -> CustomerOrders {
        CustomerOrders {
            placed,
            awaiting_payment,
            delivered,
        }
    }

    #[test]
    fn first_order_coupon_needs_an_account_without_orders() {
        let first = coupon(true, None);
        assert_eq!(customer_orders_rejection(&first, &orders(0, 0, 0)), None);
        assert_eq!(
            customer_orders_rejection(&first, &orders(1, 0, 0)).unwrap(),
            "This coupon is only for your first order"
        );
        assert!(customer_orders_rejection(&first, &orders(1, 1, 0))
            .unwrap()
            .contains("waiting for payment"));
        assert!(!customer_orders_rejection(&first, &orders(2, 1, 1))
            .unwrap()
            .contains("waiting for payment"));
    }

    #[test]
    fn loyalty_coupon_counts_delivered_orders_only() {
        let loyal = coupon(false, Some(5));
        assert_eq!(
            customer_orders_rejection(&loyal, &orders(9, 0, 4)).unwrap(),
            "This coupon unlocks after 5 delivered orders. You have 4 so far"
        );
        assert_eq!(customer_orders_rejection(&loyal, &orders(5, 0, 5)), None);
        assert_eq!(
            customer_orders_rejection(&coupon(false, None), &orders(9, 9, 0)),
            None
        );
    }

    #[tokio::test]
    async fn check_per_customer_limit_no_limit_returns_true() {
        let coupon = coupons::Model {
            coupon_id: 1,
            code: "X".to_string(),
            discount_type: DiscountType::Percentage,
            discount_value: 10,
            min_order_value_paise: None,
            max_discount_paise: None,
            usage_limit: None,
            usage_count: None,
            max_uses_per_customer: None,
            first_order_only: 0,
            min_delivered_orders: None,
            coupon_status: Some(CouponStatus::Active),
            starts_at: chrono::Utc::now(),
            ends_at: None,
            created_at: None,
        };
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![coupon]])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let ok = check_per_customer_limit(&txn, 1, 100).await.expect("check");
        assert!(ok);
    }

    #[tokio::test]
    async fn check_coupon_scope_empty_scope_returns_true() {
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![Vec::<coupon_scope::Model>::new()])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let cart = vec![CartProduct {
            product_id: 1,
            category_id: Some(5),
        }];
        let ok = check_coupon_scope(&txn, 1, &cart).await.expect("check");
        assert!(ok);
    }

    #[tokio::test]
    async fn check_coupon_scope_allowlist_product_match_returns_true() {
        use core_db_entities::entity::sea_orm_active_enums::ScopeType;
        let scope = coupon_scope::Model {
            id: 1,
            coupon_id: 1,
            scope_type: ScopeType::Product,
            scope_id: 10,
            is_allowlist: 1,
        };
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![scope]])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let cart = vec![CartProduct {
            product_id: 10,
            category_id: Some(5),
        }];
        let ok = check_coupon_scope(&txn, 1, &cart).await.expect("check");
        assert!(ok);
    }

    #[tokio::test]
    async fn check_coupon_scope_denylist_product_match_returns_false() {
        use core_db_entities::entity::sea_orm_active_enums::ScopeType;
        let scope = coupon_scope::Model {
            id: 1,
            coupon_id: 1,
            scope_type: ScopeType::Product,
            scope_id: 10,
            is_allowlist: 0,
        };
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![vec![scope]])
            .into_connection();
        let txn = db.begin().await.expect("begin");
        let cart = vec![CartProduct {
            product_id: 10,
            category_id: Some(5),
        }];
        let ok = check_coupon_scope(&txn, 1, &cart).await.expect("check");
        assert!(!ok);
    }
}
