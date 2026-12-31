//! Counts a coupon use against "total uses" and "uses per customer" when an online payment is
//! confirmed, and gives it back when the whole order is cancelled. Cash on delivery orders cannot
//! use coupons.

use crate::handlers::db_errors::map_db_error_to_status;
use chrono::Utc;
use core_db_entities::entity::{coupon_redemptions, coupons, orders};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait,
    DatabaseTransaction, DbBackend, DbErr, EntityTrait, QueryFilter, QuerySelect, Statement,
};
use tonic::Status;

fn is_duplicate_redemption(err: &DbErr) -> bool {
    match err {
        DbErr::Exec(exec) => {
            let message = exec.to_string();
            message.contains("Duplicate entry") || message.contains("1062")
        }
        _ => false,
    }
}

/// Records one use for the order, once however often it is called. Returns false, recording
/// nothing, if the coupon's total uses have run out.
pub async fn record_coupon_use(
    txn: &DatabaseTransaction,
    coupon_id: i64,
    user_id: i64,
    order_id: i64,
) -> Result<bool, Status> {
    coupons::Entity::find_by_id(coupon_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found(format!("Coupon {} not found", coupon_id)))?;

    let redemption = coupon_redemptions::ActiveModel {
        redemption_id: ActiveValue::NotSet,
        coupon_id: ActiveValue::Set(coupon_id),
        user_id: ActiveValue::Set(user_id),
        order_id: ActiveValue::Set(order_id),
        redeemed_at: ActiveValue::Set(Some(Utc::now())),
    };
    match redemption.insert(txn).await {
        Ok(_) => {}
        // Exactly-once guard: only the request that inserts a new redemption row
        // may increment usage_count. Replay/duplicate finalize calls must be no-op.
        Err(err) if is_duplicate_redemption(&err) => return Ok(true),
        Err(err) => return Err(map_db_error_to_status(err)),
    }

    let usage_update = txn
        .execute(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Coupons
               SET usage_count = COALESCE(usage_count, 0) + 1
               WHERE coupon_id = ?
                 AND (usage_limit IS NULL OR COALESCE(usage_count, 0) < usage_limit)"#,
            [coupon_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    if usage_update.rows_affected() > 0 {
        return Ok(true);
    }
    coupon_redemptions::Entity::delete_many()
        .filter(coupon_redemptions::Column::CouponId.eq(coupon_id))
        .filter(coupon_redemptions::Column::OrderId.eq(order_id))
        .exec(txn)
        .await
        .map_err(map_db_error_to_status)?;
    Ok(false)
}

/// Gives back the use an order recorded, once however often it is called. For orders cancelled in
/// full by the customer or the shop; not for partial cancellations, refused parcels or refunds.
/// Orders that never recorded a use are left alone.
pub async fn release_coupon_use(txn: &DatabaseTransaction, order_id: i64) -> Result<(), Status> {
    let coupon_id = orders::Entity::find_by_id(order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .and_then(|order| order.applied_coupon_id);
    let Some(coupon_id) = coupon_id else {
        return Ok(());
    };
    // Same lock order as recording a use: the coupon, then its redemption row.
    coupons::Entity::find_by_id(coupon_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?;
    let removed = coupon_redemptions::Entity::delete_many()
        .filter(coupon_redemptions::Column::CouponId.eq(coupon_id))
        .filter(coupon_redemptions::Column::OrderId.eq(order_id))
        .exec(txn)
        .await
        .map_err(map_db_error_to_status)?;
    if removed.rows_affected > 0 {
        txn.execute(Statement::from_sql_and_values(
            DbBackend::MySql,
            "UPDATE Coupons SET usage_count = usage_count - 1 WHERE coupon_id = ? AND usage_count > 0",
            [coupon_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    }
    Ok(())
}
