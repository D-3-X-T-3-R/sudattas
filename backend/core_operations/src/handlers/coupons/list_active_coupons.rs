//! Customer-facing: list currently-usable coupons (active, in date window, not exhausted) so the
//! storefront can show an "Available offers" list instead of requiring the customer to already
//! know a code. When the account is known, coupons it may not use (used up, not a first order, not
//! enough delivered orders) are left out. Scope is not checked against a specific cart — that and
//! everything else still happens for real at `estimate_checkout_shipping`/`place_order` when a code is applied.

use crate::handlers::coupons::eligibility::{
    check_per_customer_limit, customer_orders_rejection, depends_on_customer_orders,
    load_customer_orders,
};
use chrono::Utc;
use core_db_entities::entity::coupons;
use core_db_entities::entity::sea_orm_active_enums::CouponStatus;
use proto::proto::core::{ListActiveCouponsRequest, PublicCouponResponse, PublicCouponsResponse};
use sea_orm::{ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

pub async fn list_active_coupons(
    txn: &DatabaseTransaction,
    request: Request<ListActiveCouponsRequest>,
) -> Result<Response<PublicCouponsResponse>, Status> {
    let req = request.into_inner();
    let now = Utc::now();

    let candidates = coupons::Entity::find()
        .filter(
            coupons::Column::CouponStatus
                .eq(CouponStatus::Active)
                .or(coupons::Column::CouponStatus.is_null()),
        )
        .all(txn)
        .await
        .map_err(|e| Status::internal(e.to_string()))?;

    let mut eligible: Vec<coupons::Model> = candidates
        .into_iter()
        .filter(|c| c.starts_at <= now)
        .filter(|c| c.ends_at.map(|e| e >= now).unwrap_or(true))
        .filter(|c| match (c.usage_limit, c.usage_count) {
            (Some(limit), Some(used)) => used < limit,
            _ => true,
        })
        .collect();

    if let Some(user_id) = req.user_id {
        let orders = if eligible.iter().any(depends_on_customer_orders) {
            load_customer_orders(txn, user_id, false).await?
        } else {
            Default::default()
        };
        let mut usable = Vec::with_capacity(eligible.len());
        for coupon in eligible {
            if customer_orders_rejection(&coupon, &orders).is_some() {
                continue;
            }
            if coupon.max_uses_per_customer.is_some()
                && !check_per_customer_limit(txn, coupon.coupon_id, user_id).await?
            {
                continue;
            }
            usable.push(coupon);
        }
        eligible = usable;
    }

    // Soonest-expiring first; coupons with no expiry sort last.
    eligible.sort_by_key(|c| c.ends_at.unwrap_or(chrono::DateTime::<Utc>::MAX_UTC));

    let items = eligible
        .into_iter()
        .map(|c| PublicCouponResponse {
            coupon_id: c.coupon_id,
            code: c.code,
            discount_type: format!("{:?}", c.discount_type).to_lowercase(),
            discount_value: c.discount_value,
            min_order_value_paise: c.min_order_value_paise,
            max_discount_paise: c.max_discount_paise,
            first_order_only: c.first_order_only != 0,
            min_delivered_orders: c.min_delivered_orders,
            ends_at: c.ends_at.map(|e| e.to_rfc3339()),
        })
        .collect();

    Ok(Response::new(PublicCouponsResponse { items }))
}
