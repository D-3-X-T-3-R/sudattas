use proto::proto::core::{
    AdminMarkOrderDeliveredRequest, AdminMarkOrderShippedRequest, CancelOrderItemsRequest,
    CreateOrderRequest, DeleteOrderRequest, EstimateCheckoutShippingRequest, GetOrderStatsRequest,
    OrderStatusCount as ProtoOrderStatusCount, PlaceOrderAdminLineItem, PlaceOrderAdminRequest,
    PlaceOrderRequest, SearchOrderRequest, SearchOrderStatusRequest, UpdateOrderRequest,
    UpdatePickupTargetRequest,
};
use tracing::instrument;

use super::schema::{
    AdminMarkOrderDeliveredInput, AdminMarkOrderShippedInput, CancelOrderItemsInput,
    CheckoutShippingEstimate, CreateOrderInput, EstimateCheckoutShippingInput, GetOrderStatsInput,
    NewOrder, Order, OrderMutation, OrderStats, OrderStatus, OrderStatusCount,
    PickupTargetUpdateResult, PlaceOrderAdminInput, SearchOrder, UpdatePickupTargetInput,
};
use crate::resolvers::{
    convert,
    error::GqlError,
    grpc_client,
    utils::{connect_grpc_client, parse_i64, parse_optional_id, to_i64, to_option_i64},
};

/// A key that cannot be passed on stops the order. Without it, a repeated request would be free to
/// place a second one.
fn parse_idempotency_key(
    key: Option<&str>,
) -> Result<Option<proto::tonic::metadata::AsciiMetadataValue>, GqlError> {
    key.map(|key| {
        key.parse().map_err(|_| {
            GqlError::new(
                "Invalid idempotency key",
                crate::resolvers::error::Code::InvalidArgument,
            )
        })
    })
    .transpose()
}

#[instrument(skip_all)]
pub(crate) async fn place_order(
    order: NewOrder,
    user_id: String,
    request_id: Option<&str>,
    idempotency_key: Option<&str>,
) -> Result<Vec<Order>, GqlError> {
    let idempotency_key = parse_idempotency_key(idempotency_key)?;
    let mut client = grpc_client::connect_grpc_client_with_metadata(request_id).await?;

    let mut req = proto::tonic::Request::new(PlaceOrderRequest {
        user_id: to_i64(Some(user_id)),
        shipping_address_id: to_i64(order.shipping_address_id),
        coupon_code: order.coupon_code,
        selected_cart_ids: order
            .selected_cart_ids
            .unwrap_or_default()
            .into_iter()
            .map(|id| parse_i64(&id, "selected_cart_id"))
            .collect::<Result<Vec<_>, _>>()?,
        payment_mode: order.payment_mode,
    });

    if let Some(key) = idempotency_key {
        req.metadata_mut().insert("idempotency-key", key);
    }

    let response = client.place_order(req).await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn estimate_checkout_shipping(
    input: EstimateCheckoutShippingInput,
    user_id: String,
    request_id: Option<&str>,
) -> Result<CheckoutShippingEstimate, GqlError> {
    let mut client = grpc_client::connect_grpc_client_with_metadata(request_id).await?;
    let response = client
        .estimate_checkout_shipping(EstimateCheckoutShippingRequest {
            shipping_address_id: parse_i64(&input.shipping_address_id, "shipping_address_id")?,
            user_id: parse_i64(&user_id, "user_id")?,
            coupon_code: input.coupon_code,
            selected_cart_ids: input
                .selected_cart_ids
                .unwrap_or_default()
                .into_iter()
                .map(|id| parse_i64(&id, "selected_cart_id"))
                .collect::<Result<Vec<_>, _>>()?,
        })
        .await?;
    let row = response.into_inner();
    Ok(CheckoutShippingEstimate {
        shipping_amount_paise: row.shipping_amount_paise,
        courier_name: row.courier_name,
        estimated_delivery_days: row.estimated_delivery_days,
        item_subtotal_paise: row.item_subtotal_paise,
        order_total_paise: row.order_total_paise,
        quote_available: row.quote_available,
        note: row.note,
    })
}

#[instrument(skip_all)]
pub(crate) async fn search_order_status() -> Result<Vec<OrderStatus>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .search_order_status(SearchOrderStatusRequest {})
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(|r| OrderStatus {
            status_id: r.status_id.to_string(),
            status_name: r.status_name,
        })
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn search_order(search: SearchOrder) -> Result<Vec<Order>, GqlError> {
    let user_id = parse_optional_id(Some(search.user_id), "user id")?;
    let order_id = parse_optional_id(search.order_id, "order id")?;
    let mut client = connect_grpc_client().await?;

    let response = client
        .search_order(SearchOrderRequest {
            user_id,
            order_id,
            order_date_start: to_option_i64(search.order_date_start),
            order_date_end: to_option_i64(search.order_date_end),
            status_id: to_option_i64(search.status_id),
            limit: crate::graphql_limits::cap_page_size(to_option_i64(search.limit)),
            offset: to_option_i64(search.offset),
        })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn get_order_stats(input: GetOrderStatsInput) -> Result<OrderStats, GqlError> {
    let mut client = connect_grpc_client().await?;
    let resp = client
        .get_order_stats(GetOrderStatsRequest {
            order_date_start: to_option_i64(input.order_date_start),
            order_date_end: to_option_i64(input.order_date_end),
        })
        .await?
        .into_inner();
    Ok(OrderStats {
        total_orders: resp.total_orders.to_string(),
        total_revenue_paise: resp.total_revenue_paise.to_string(),
        by_status: resp
            .by_status
            .into_iter()
            .map(|s: ProtoOrderStatusCount| OrderStatusCount {
                status_id: s.status_id.to_string(),
                status_name: s.status_name,
                count: s.count.to_string(),
            })
            .collect(),
        customer_count: resp.customer_count.to_string(),
    })
}

#[instrument(skip_all)]
pub(crate) async fn delete_order(
    order_id: String,
    acting_user_id: Option<i64>,
) -> Result<Vec<Order>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let response = client
        .delete_order(DeleteOrderRequest {
            order_id: parse_i64(&order_id, "order_id")?,
            acting_user_id,
        })
        .await
        .map_err(crate::resolvers::error::map_err)?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn cancel_order_items(
    input: CancelOrderItemsInput,
    acting_user_id: Option<i64>,
) -> Result<Vec<Order>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let order_detail_ids = input
        .order_detail_ids
        .into_iter()
        .map(|id| parse_i64(&id, "order_detail_id"))
        .collect::<Result<Vec<_>, _>>()?;
    let response = client
        .cancel_order_items(CancelOrderItemsRequest {
            order_id: parse_i64(&input.order_id, "order_id")?,
            order_detail_ids,
            acting_user_id,
        })
        .await
        .map_err(crate::resolvers::error::map_err)?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn update_order(order: OrderMutation) -> Result<Vec<Order>, GqlError> {
    let mut client = connect_grpc_client().await?;

    let response = client
        .update_order(UpdateOrderRequest {
            order_id: to_i64(order.order_id),
            user_id: to_i64(order.user_id),
            status_id: to_i64(order.status_id),
            shipping_address_id: to_i64(order.shipping_address_id),
            total_amount_paise: parse_i64(&order.total_amount_paise, "total_amount_paise")?,
        })
        .await?;

    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn create_order_admin(input: CreateOrderInput) -> Result<Vec<Order>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .create_order(CreateOrderRequest {
            user_id: parse_i64(&input.user_id, "user_id")?,
            shipping_address_id: parse_i64(&input.shipping_address_id, "shipping_address_id")?,
            status_id: parse_i64(&input.status_id, "status_id")?,
            total_amount_paise: parse_i64(&input.total_amount_paise, "total_amount_paise")?,
            subtotal_minor: to_option_i64(input.subtotal_minor),
            shipping_minor: to_option_i64(input.shipping_minor),
            tax_total_minor: to_option_i64(input.tax_total_minor),
            discount_total_minor: to_option_i64(input.discount_total_minor),
            grand_total_minor: to_option_i64(input.grand_total_minor),
            applied_coupon_id: to_option_i64(input.applied_coupon_id),
            applied_coupon_code: input.applied_coupon_code,
            applied_discount_paise: input
                .applied_discount_paise
                .as_deref()
                .map(|s| s.parse::<i32>())
                .transpose()
                .map_err(|_| {
                    GqlError::new(
                        "Failed to parse applied_discount_paise",
                        crate::resolvers::error::Code::InvalidArgument,
                    )
                })?,
            payment_method: input.payment_method,
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

/// Admin: place a full order (order + line items + immediate confirm/capture/invoice/event) in
/// one atomic call, mirroring real checkout's COD path exactly except for a live Razorpay step.
#[instrument(skip_all)]
pub(crate) async fn place_order_admin(
    input: PlaceOrderAdminInput,
    idempotency_key: Option<&str>,
) -> Result<Vec<Order>, GqlError> {
    let idempotency_key = parse_idempotency_key(idempotency_key)?;
    let mut client = connect_grpc_client().await?;
    let line_items = input
        .line_items
        .into_iter()
        .map(|l| {
            Ok(PlaceOrderAdminLineItem {
                variant_id: parse_i64(&l.variant_id, "variant_id")?,
                quantity: parse_i64(&l.quantity, "quantity")?,
                price_paise: parse_i64(&l.price_paise, "price_paise")?,
            })
        })
        .collect::<Result<Vec<_>, GqlError>>()?;
    let mut request = proto::tonic::Request::new(PlaceOrderAdminRequest {
        user_id: parse_i64(&input.user_id, "user_id")?,
        shipping_address_id: parse_i64(&input.shipping_address_id, "shipping_address_id")?,
        payment_method: input.payment_method,
        line_items,
        shipping_minor: parse_optional_id(input.shipping_minor, "shipping_minor")?,
        applied_coupon_id: parse_optional_id(input.applied_coupon_id, "applied_coupon_id")?,
        applied_coupon_code: input.applied_coupon_code,
        applied_discount_paise: input
            .applied_discount_paise
            .as_deref()
            .map(|s| s.parse::<i32>())
            .transpose()
            .map_err(|_| {
                GqlError::new(
                    "Failed to parse applied_discount_paise",
                    crate::resolvers::error::Code::InvalidArgument,
                )
            })?,
        allow_over_limit: input.allow_over_limit.unwrap_or(false),
    });
    if let Some(key) = idempotency_key {
        request.metadata_mut().insert("idempotency-key", key);
    }
    let response = client.place_order_admin(request).await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(convert::order_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn admin_mark_order_shipped(
    input: AdminMarkOrderShippedInput,
) -> Result<bool, GqlError> {
    let mut client = connect_grpc_client().await?;
    let _ = client
        .admin_mark_order_shipped(AdminMarkOrderShippedRequest {
            order_id: parse_i64(&input.order_id, "order_id")?,
            awb_code: input.awb_code,
            carrier: input.carrier,
            shiprocket_book: input.shiprocket_book,
            shiprocket_order_id: None,
            shiprocket_status_id: None,
            shiprocket_status_label: None,
        })
        .await?;
    Ok(true)
}

#[instrument(skip_all)]
pub(crate) async fn admin_mark_order_delivered(
    input: AdminMarkOrderDeliveredInput,
) -> Result<bool, GqlError> {
    let mut client = connect_grpc_client().await?;
    let _ = client
        .admin_mark_order_delivered(AdminMarkOrderDeliveredRequest {
            order_id: parse_i64(&input.order_id, "order_id")?,
        })
        .await?;
    Ok(true)
}

#[instrument(skip_all)]
pub(crate) async fn update_pickup_target(
    input: UpdatePickupTargetInput,
    actor_id: Option<String>,
) -> Result<PickupTargetUpdateResult, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .update_pickup_target(UpdatePickupTargetRequest {
            order_id: parse_i64(&input.order_id, "order_id")?,
            pickup_target_at: input.pickup_target_at,
            reason: input.reason,
            actor_id,
        })
        .await?;
    let row = response.into_inner();
    Ok(PickupTargetUpdateResult {
        order_id: row.order_id.to_string(),
        pickup_target_at: row.pickup_target_at,
        pickup_target_reason: row.pickup_target_reason,
        pickup_target_set_by: row.pickup_target_set_by,
        pickup_target_updated_at: row.pickup_target_updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolvers::error::Code;

    /// Dropping the key quietly would leave a repeated request free to place a second order.
    #[tokio::test]
    async fn l9_an_unusable_idempotency_key_stops_the_order() {
        let order = NewOrder {
            shipping_address_id: "1".into(),
            coupon_code: None,
            selected_cart_ids: Some(vec!["1".into()]),
            payment_mode: None,
        };
        let refused = place_order(order, "1".into(), None, Some("bad\nkey"))
            .await
            .unwrap_err();
        assert_eq!(refused.code, Code::InvalidArgument, "{}", refused.message);
    }
}
