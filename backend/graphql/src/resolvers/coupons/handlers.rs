use proto::proto::core::{
    ApplyCouponRequest, CouponAdminResponse, CouponResponse, CreateCouponRequest,
    DeleteCouponAdminRequest, ListActiveCouponsRequest, PublicCouponResponse,
    SearchCouponAdminRequest, UpdateCouponRequest, ValidateCouponRequest,
};
use tracing::instrument;

use super::schema::{
    ApplyCoupon, Coupon, CouponAdmin, CreateCouponInput, DeleteCouponAdminInput, PublicCoupon,
    SearchCouponAdminInput, UpdateCouponInput, ValidateCoupon,
};
use crate::resolvers::{
    error::GqlError,
    utils::{connect_grpc_client, parse_i64},
};

fn coupon_response_to_gql(c: CouponResponse) -> Coupon {
    Coupon {
        coupon_id: c.coupon_id.to_string(),
        code: c.code,
        discount_type: c.discount_type,
        discount_value: c.discount_value,
        discount_amount_paise: c.discount_amount_paise.to_string(),
        final_amount_paise: c.final_amount_paise.to_string(),
        is_valid: c.is_valid,
        reason: c.reason,
    }
}

#[instrument(skip_all)]
pub(crate) async fn validate_coupon(
    input: ValidateCoupon,
    user_id: &str,
) -> Result<Vec<Coupon>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .validate_coupon(ValidateCouponRequest {
            code: input.code,
            order_amount_paise: parse_i64(&input.order_amount_paise, "order_amount_paise")?,
            user_id: Some(parse_i64(user_id, "user id")?),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(coupon_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn apply_coupon(
    input: ApplyCoupon,
    user_id: &str,
) -> Result<Vec<Coupon>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .apply_coupon(ApplyCouponRequest {
            code: input.code,
            order_amount_paise: parse_i64(&input.order_amount_paise, "order_amount_paise")?,
            user_id: Some(parse_i64(user_id, "user id")?),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(coupon_response_to_gql)
        .collect())
}

fn public_coupon_response_to_gql(c: PublicCouponResponse) -> PublicCoupon {
    PublicCoupon {
        coupon_id: c.coupon_id.to_string(),
        code: c.code,
        discount_type: c.discount_type,
        discount_value: c.discount_value,
        min_order_value_paise: c.min_order_value_paise,
        max_discount_paise: c.max_discount_paise,
        first_order_only: c.first_order_only,
        min_delivered_orders: c.min_delivered_orders,
        ends_at: c.ends_at,
    }
}

#[instrument(skip_all)]
pub(crate) async fn list_active_coupons(user_id: &str) -> Result<Vec<PublicCoupon>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .list_active_coupons(ListActiveCouponsRequest {
            user_id: Some(parse_i64(user_id, "user id")?),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(public_coupon_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn create_coupon_admin(input: CreateCouponInput) -> Result<bool, GqlError> {
    let mut client = connect_grpc_client().await?;
    let _ = client
        .create_coupon(CreateCouponRequest {
            code: input.code,
            discount_type: input.discount_type,
            discount_value: input.discount_value,
            min_order_value_paise: input.min_order_value_paise,
            max_discount_paise: input.max_discount_paise,
            usage_limit: input.usage_limit,
            max_uses_per_customer: input.max_uses_per_customer,
            first_order_only: input.first_order_only.unwrap_or(false),
            min_delivered_orders: input.min_delivered_orders,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
        })
        .await?;
    Ok(true)
}

#[instrument(skip_all)]
pub(crate) async fn update_coupon_admin(input: UpdateCouponInput) -> Result<bool, GqlError> {
    let mut client = connect_grpc_client().await?;
    let _ = client
        .update_coupon(UpdateCouponRequest {
            coupon_id: crate::resolvers::utils::to_i64(Some(input.coupon_id)),
            status: input.status,
            usage_limit: input.usage_limit,
            max_uses_per_customer: input.max_uses_per_customer,
            ends_at: input.ends_at,
        })
        .await?;
    Ok(true)
}

fn coupon_admin_response_to_gql(c: CouponAdminResponse) -> CouponAdmin {
    CouponAdmin {
        coupon_id: c.coupon_id.to_string(),
        code: c.code,
        discount_type: c.discount_type,
        discount_value: c.discount_value,
        min_order_value_paise: c.min_order_value_paise,
        max_discount_paise: c.max_discount_paise,
        first_order_only: c.first_order_only,
        min_delivered_orders: c.min_delivered_orders,
        usage_limit: c.usage_limit,
        usage_count: c.usage_count,
        max_uses_per_customer: c.max_uses_per_customer,
        status: c.status,
        starts_at: c.starts_at,
        ends_at: c.ends_at,
    }
}

#[instrument(skip_all)]
pub(crate) async fn search_coupon_admin(
    input: SearchCouponAdminInput,
) -> Result<Vec<CouponAdmin>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let coupon_id = input
        .coupon_id
        .as_deref()
        .map(|s| parse_i64(s, "coupon id"))
        .transpose()?
        .unwrap_or(0);
    let response = client
        .search_coupon_admin(SearchCouponAdminRequest { coupon_id })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(coupon_admin_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn delete_coupon_admin(
    input: DeleteCouponAdminInput,
) -> Result<Vec<CouponAdmin>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .delete_coupon_admin(DeleteCouponAdminRequest {
            coupon_id: parse_i64(&input.coupon_id, "coupon id")?,
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(coupon_admin_response_to_gql)
        .collect())
}
