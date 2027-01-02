//! P1 Admin: create coupon (code, discount, limits, expiry).

use crate::handlers::db_errors::map_db_error_to_status;
use chrono::{DateTime, Utc};
use core_db_entities::entity::coupons;
use core_db_entities::entity::sea_orm_active_enums::{CouponStatus, DiscountType};
use proto::proto::core::{CouponAdminResponse, CouponsAdminResponse, CreateCouponRequest};
use sea_orm::{ActiveModelTrait, ActiveValue, DatabaseTransaction};
use tonic::{Request, Response, Status};

/// When the coupon ends. An unclear date is refused, or the coupon would never expire.
#[allow(clippy::result_large_err)]
pub(super) fn parse_end(ends_at: &str, starts_at: DateTime<Utc>) -> Result<DateTime<Utc>, Status> {
    let end = DateTime::parse_from_rfc3339(ends_at)
        .map_err(|_| Status::invalid_argument("ends_at must be RFC3339"))?
        .with_timezone(&Utc);
    if end <= starts_at {
        return Err(Status::invalid_argument("ends_at must be after starts_at"));
    }
    Ok(end)
}

pub async fn create_coupon(
    txn: &DatabaseTransaction,
    request: Request<CreateCouponRequest>,
) -> Result<Response<CouponsAdminResponse>, Status> {
    let req = request.into_inner();

    if req.code.is_empty() {
        return Err(Status::invalid_argument("code is required"));
    }
    let starts_at = DateTime::parse_from_rfc3339(&req.starts_at)
        .map_err(|_| Status::invalid_argument("starts_at must be RFC3339"))?
        .with_timezone(&Utc);
    let ends_at = match req.ends_at.as_deref() {
        None | Some("") => None,
        Some(s) => Some(parse_end(s, starts_at)?),
    };

    let discount_type = match req.discount_type.to_lowercase().as_str() {
        "percentage" => DiscountType::Percentage,
        "fixed_amount" => DiscountType::FixedAmount,
        _ => {
            return Err(Status::invalid_argument(
                "discount_type must be percentage or fixed_amount",
            ))
        }
    };

    if req.discount_value <= 0 {
        return Err(Status::invalid_argument(
            "discount_value must be greater than zero",
        ));
    }
    if discount_type == DiscountType::Percentage && req.discount_value > 100 {
        return Err(Status::invalid_argument(
            "a percentage discount must be between 1 and 100",
        ));
    }
    for (field, value) in [
        ("min_order_value_paise", req.min_order_value_paise),
        ("usage_limit", req.usage_limit),
        ("max_uses_per_customer", req.max_uses_per_customer),
    ] {
        if value.is_some_and(|v| v < 0) {
            return Err(Status::invalid_argument(format!(
                "{field} must not be negative"
            )));
        }
    }

    if let Some(cap) = req.max_discount_paise {
        if discount_type != DiscountType::Percentage {
            return Err(Status::invalid_argument(
                "max_discount_paise applies only to percentage coupons",
            ));
        }
        if cap <= 0 {
            return Err(Status::invalid_argument(
                "max_discount_paise must be greater than zero",
            ));
        }
    }

    if let Some(orders) = req.min_delivered_orders {
        if orders <= 0 {
            return Err(Status::invalid_argument(
                "min_delivered_orders must be greater than zero",
            ));
        }
        if req.first_order_only {
            return Err(Status::invalid_argument(
                "a coupon cannot be for first orders and for loyal customers",
            ));
        }
    }

    let model = coupons::ActiveModel {
        coupon_id: ActiveValue::NotSet,
        code: ActiveValue::Set(req.code),
        discount_type: ActiveValue::Set(discount_type),
        discount_value: ActiveValue::Set(req.discount_value),
        min_order_value_paise: ActiveValue::Set(req.min_order_value_paise),
        max_discount_paise: ActiveValue::Set(req.max_discount_paise),
        usage_limit: ActiveValue::Set(req.usage_limit),
        usage_count: ActiveValue::Set(Some(0)),
        max_uses_per_customer: ActiveValue::Set(req.max_uses_per_customer),
        first_order_only: ActiveValue::Set(i8::from(req.first_order_only)),
        min_delivered_orders: ActiveValue::Set(req.min_delivered_orders),
        coupon_status: ActiveValue::Set(Some(CouponStatus::Active)),
        starts_at: ActiveValue::Set(starts_at),
        ends_at: ActiveValue::Set(ends_at),
        created_at: ActiveValue::Set(Some(Utc::now())),
    };

    let inserted = model.insert(txn).await.map_err(map_db_error_to_status)?;
    Ok(Response::new(CouponsAdminResponse {
        items: vec![model_to_admin_response(inserted)],
    }))
}

pub fn model_to_admin_response(m: coupons::Model) -> CouponAdminResponse {
    let status = m
        .coupon_status
        .as_ref()
        .map(|s| format!("{:?}", s).to_lowercase())
        .unwrap_or_else(|| "active".to_string());
    CouponAdminResponse {
        coupon_id: m.coupon_id,
        code: m.code,
        discount_type: format!("{:?}", m.discount_type).to_lowercase(),
        discount_value: m.discount_value,
        min_order_value_paise: m.min_order_value_paise,
        max_discount_paise: m.max_discount_paise,
        usage_limit: m.usage_limit,
        usage_count: m.usage_count,
        max_uses_per_customer: m.max_uses_per_customer,
        first_order_only: m.first_order_only != 0,
        min_delivered_orders: m.min_delivered_orders,
        status,
        starts_at: m.starts_at.to_rfc3339(),
        ends_at: m.ends_at.map(|t| t.to_rfc3339()),
    }
}
