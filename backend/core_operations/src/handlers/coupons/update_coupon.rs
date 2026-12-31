//! P1 Admin: update coupon (disable, set limits/expiry).

use crate::handlers::coupons::create_coupon::model_to_admin_response;
use crate::handlers::db_errors::map_db_error_to_status;
use chrono::{DateTime, Utc};
use core_db_entities::entity::coupons;
use core_db_entities::entity::sea_orm_active_enums::CouponStatus;
use proto::proto::core::{CouponsAdminResponse, UpdateCouponRequest};
use sea_orm::{ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait, IntoActiveModel};
use tonic::{Request, Response, Status};

/// Left out: unchanged. 0: no limit.
fn new_limit(value: Option<i32>, field: &str) -> Result<ActiveValue<Option<i32>>, String> {
    match value {
        None => Ok(ActiveValue::NotSet),
        Some(0) => Ok(ActiveValue::Set(None)),
        Some(limit) if limit > 0 => Ok(ActiveValue::Set(Some(limit))),
        Some(_) => Err(format!("{field} must not be negative")),
    }
}

pub async fn update_coupon(
    txn: &DatabaseTransaction,
    request: Request<UpdateCouponRequest>,
) -> Result<Response<CouponsAdminResponse>, Status> {
    let req = request.into_inner();

    let existing = coupons::Entity::find_by_id(req.coupon_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found(format!("Coupon {} not found", req.coupon_id)))?;

    let starts_at = existing.starts_at;
    let mut active: coupons::ActiveModel = existing.into_active_model();

    if let Some(ref s) = req.status {
        let status = match s.to_lowercase().as_str() {
            "active" => CouponStatus::Active,
            "inactive" => CouponStatus::Inactive,
            _ => {
                return Err(Status::invalid_argument(
                    "status must be active or inactive",
                ))
            }
        };
        active.coupon_status = ActiveValue::Set(Some(status));
    }
    if let limit @ ActiveValue::Set(_) =
        new_limit(req.usage_limit, "usage_limit").map_err(Status::invalid_argument)?
    {
        active.usage_limit = limit;
    }
    if let limit @ ActiveValue::Set(_) =
        new_limit(req.max_uses_per_customer, "max_uses_per_customer")
            .map_err(Status::invalid_argument)?
    {
        active.max_uses_per_customer = limit;
    }
    if let Some(ref s) = req.ends_at {
        if s.is_empty() {
            active.ends_at = ActiveValue::Set(None);
        } else {
            let dt = DateTime::parse_from_rfc3339(s)
                .map_err(|_| Status::invalid_argument("ends_at must be RFC3339"))?
                .with_timezone(&Utc);
            if dt <= starts_at {
                return Err(Status::invalid_argument("ends_at must be after starts_at"));
            }
            active.ends_at = ActiveValue::Set(Some(dt));
        }
    }

    let updated = active.update(txn).await.map_err(map_db_error_to_status)?;
    Ok(Response::new(CouponsAdminResponse {
        items: vec![model_to_admin_response(updated)],
    }))
}
