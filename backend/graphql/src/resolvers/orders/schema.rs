use juniper::{graphql_object, FieldResult, GraphQLInputObject};

use crate::resolvers::money::{money_from_paise, Money};
use crate::resolvers::order_details::schema::{OrderDetails, SearchOrderDetails};

#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Order {
    pub user_id: String,
    pub order_date: String,
    pub shipping_address_id: String,
    pub total_amount_paise: i64,
    pub total_amount_formatted: String,
    pub status_id: String,
    pub order_id: String,
    /// Immutable external reference (Shiprocket channel id format); not the internal numeric id.
    pub public_order_ref: String,
    /// refund_pending | refund_processed | refund_failed | refund_not_applicable (from Orders.refund_settlement_status).
    pub refund_settlement_status: Option<String>,
    /// "prepaid" | "cod" (nullable for historical rows)
    pub payment_method: Option<String>,
    pub cancel_window_ends_at: Option<String>,
    pub earliest_booking_at: Option<String>,
    pub pickup_target_at: Option<String>,
    pub fulfillment_status: Option<String>,
    pub invoice_id: Option<String>,
    pub invoice_number: Option<String>,
    pub invoice_generated_at: Option<String>,
    pub invoice_available: bool,
}

#[graphql_object(context = crate::Context)]
#[graphql(description = "Order Data")]
impl Order {
    async fn user_id(&self) -> &String {
        &self.user_id
    }

    async fn order_date(&self) -> &String {
        &self.order_date
    }

    async fn shipping_address_id(&self) -> &String {
        &self.shipping_address_id
    }

    /// Total in paise (integer minor units).
    async fn total_amount_paise(&self) -> String {
        self.total_amount_paise.to_string()
    }

    /// Formatted display string (e.g. "₹499.00").
    async fn total_amount_formatted(&self) -> &String {
        &self.total_amount_formatted
    }

    /// Money type: amount_paise, currency, formatted (avoids float).
    async fn total_amount_money(&self) -> Money {
        money_from_paise(self.total_amount_paise, Some("INR"))
    }

    async fn status_id(&self) -> &String {
        &self.status_id
    }

    async fn order_id(&self) -> &String {
        &self.order_id
    }

    async fn public_order_ref(&self) -> &String {
        &self.public_order_ref
    }

    async fn refund_settlement_status(&self) -> Option<&String> {
        self.refund_settlement_status.as_ref()
    }

    async fn payment_method(&self) -> Option<&String> {
        self.payment_method.as_ref()
    }

    async fn cancel_window_ends_at(&self) -> Option<&String> {
        self.cancel_window_ends_at.as_ref()
    }

    async fn earliest_booking_at(&self) -> Option<&String> {
        self.earliest_booking_at.as_ref()
    }

    async fn pickup_target_at(&self) -> Option<&String> {
        self.pickup_target_at.as_ref()
    }

    async fn fulfillment_status(&self) -> Option<&String> {
        self.fulfillment_status.as_ref()
    }

    async fn invoice_id(&self) -> Option<&String> {
        self.invoice_id.as_ref()
    }

    async fn invoice_number(&self) -> Option<&String> {
        self.invoice_number.as_ref()
    }

    async fn invoice_generated_at(&self) -> Option<&String> {
        self.invoice_generated_at.as_ref()
    }

    async fn invoice_available(&self) -> bool {
        self.invoice_available
    }

    async fn invoice_url(&self) -> Option<String> {
        if self.invoice_available {
            Some(format!("/api/account/orders/{}/invoice", self.order_id))
        } else {
            None
        }
    }

    async fn order_details(&self) -> FieldResult<Vec<OrderDetails>> {
        crate::resolvers::order_details::handlers::search_order_detail(SearchOrderDetails {
            order_id: Some(self.order_id.to_string()),
            order_detail_id: None,
            variant_id: None,
            quantity: None,
            price_start_paise: None,
            price_end_paise: None,
        })
        .await
        .map_err(|e| e.into())
    }
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "New Order Data")]
pub struct NewOrder {
    /// `user_id` is intentionally absent — it is taken from the authenticated JWT claim.
    /// Clients cannot impersonate another user at checkout.
    pub shipping_address_id: String,
    /// Optional coupon code to apply a discount at checkout
    pub coupon_code: Option<String>,
    /// Explicit cart line ids selected in the bag. Checkout never falls back to the full cart.
    pub selected_cart_ids: Option<Vec<String>>,
    /// "prepaid" (default) or "cod"
    pub payment_mode: Option<String>,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Estimate checkout shipping for current cart and selected address")]
pub struct EstimateCheckoutShippingInput {
    pub shipping_address_id: String,
    pub coupon_code: Option<String>,
    pub selected_cart_ids: Option<Vec<String>>,
}

#[derive(Default, Debug, Clone)]
pub struct CheckoutShippingEstimate {
    pub shipping_amount_paise: i64,
    pub courier_name: Option<String>,
    pub estimated_delivery_days: Option<i32>,
    pub item_subtotal_paise: i64,
    pub order_total_paise: i64,
    pub quote_available: bool,
    pub note: Option<String>,
}

#[graphql_object]
#[graphql(description = "Checkout shipping estimate")]
impl CheckoutShippingEstimate {
    async fn shipping_amount_paise(&self) -> String {
        self.shipping_amount_paise.to_string()
    }
    async fn courier_name(&self) -> &Option<String> {
        &self.courier_name
    }
    async fn estimated_delivery_days(&self) -> &Option<i32> {
        &self.estimated_delivery_days
    }
    async fn item_subtotal_paise(&self) -> String {
        self.item_subtotal_paise.to_string()
    }
    async fn order_total_paise(&self) -> String {
        self.order_total_paise.to_string()
    }
    async fn quote_available(&self) -> bool {
        self.quote_available
    }
    async fn note(&self) -> &Option<String> {
        &self.note
    }
}

/// Order status row (from OrderStatus table) for admin dropdowns.
#[derive(Default, Debug, Clone)]
pub struct OrderStatus {
    pub status_id: String,
    pub status_name: String,
}

#[graphql_object]
#[graphql(description = "Order status (for admin filters)")]
impl OrderStatus {
    async fn status_id(&self) -> &String {
        &self.status_id
    }
    async fn status_name(&self) -> &String {
        &self.status_name
    }
}

#[derive(Default, Debug, Clone, GraphQLInputObject)]
pub struct SearchOrder {
    pub user_id: String,
    pub order_date_start: Option<String>,
    pub order_date_end: Option<String>,
    pub status_id: Option<String>,
    pub order_id: Option<String>,
    /// Maximum number of results to return
    pub limit: Option<String>,
    /// Number of results to skip for pagination
    pub offset: Option<String>,
}

#[derive(GraphQLInputObject, Default, Debug, Clone)]
#[graphql(description = "Filter for order-stats aggregation")]
pub struct GetOrderStatsInput {
    pub order_date_start: Option<String>,
    pub order_date_end: Option<String>,
}

#[derive(Default, Debug, Clone)]
pub struct OrderStatusCount {
    pub status_id: String,
    pub status_name: String,
    pub count: String,
}

#[graphql_object]
#[graphql(description = "Order count for one status")]
impl OrderStatusCount {
    async fn status_id(&self) -> &String {
        &self.status_id
    }
    async fn status_name(&self) -> &String {
        &self.status_name
    }
    async fn count(&self) -> &String {
        &self.count
    }
}

#[derive(Default, Debug, Clone)]
pub struct OrderStats {
    pub total_orders: String,
    pub total_revenue_paise: String,
    pub by_status: Vec<OrderStatusCount>,
    pub customer_count: String,
}

#[graphql_object]
#[graphql(description = "Aggregated order/revenue/customer stats for the admin dashboard")]
impl OrderStats {
    async fn total_orders(&self) -> &String {
        &self.total_orders
    }
    async fn total_revenue_paise(&self) -> &String {
        &self.total_revenue_paise
    }
    async fn by_status(&self) -> &Vec<OrderStatusCount> {
        &self.by_status
    }
    async fn customer_count(&self) -> &String {
        &self.customer_count
    }
}

#[derive(Default, Debug, Clone, GraphQLInputObject)]
pub struct OrderMutation {
    pub user_id: String,
    pub order_date: String,
    pub shipping_address_id: String,
    /// Total in paise
    pub total_amount_paise: String,
    pub status_id: String,
    pub order_id: String,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Create an order (admin/low-level)")]
pub struct CreateOrderInput {
    pub user_id: String,
    pub shipping_address_id: String,
    pub status_id: String,
    /// Legacy total in paise
    pub total_amount_paise: String,
    pub subtotal_minor: Option<String>,
    pub shipping_minor: Option<String>,
    pub tax_total_minor: Option<String>,
    pub discount_total_minor: Option<String>,
    pub grand_total_minor: Option<String>,
    pub applied_coupon_id: Option<String>,
    pub applied_coupon_code: Option<String>,
    pub applied_discount_paise: Option<String>,
    /// "cod" | "prepaid". "prepaid" here means payment was already collected outside this
    /// system (cash/UPI/bank transfer) — it is recorded as captured immediately, with no live
    /// payment flow triggered.
    pub payment_method: String,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "One line item for an admin-placed order")]
pub struct PlaceOrderAdminLineItemInput {
    pub variant_id: String,
    pub quantity: String,
    /// Line total in paise (unit price × quantity), not unit price.
    pub price_paise: String,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(
    description = "Admin: place a full order on a customer's behalf. Mirrors real checkout's \
    COD path exactly (order creation, immediate confirm/capture, invoice, order_event) — the \
    only differences are admin-specified line items instead of a cart, and no live Razorpay step \
    for either payment method: \"prepaid\" here means payment already happened outside this \
    system, not \"collect it now\"."
)]
pub struct PlaceOrderAdminInput {
    pub user_id: String,
    pub shipping_address_id: String,
    /// "cod" | "prepaid"
    pub payment_method: String,
    pub line_items: Vec<PlaceOrderAdminLineItemInput>,
    pub shipping_minor: Option<String>,
    pub applied_coupon_id: Option<String>,
    pub applied_coupon_code: Option<String>,
    pub applied_discount_paise: Option<String>,
    /// Send true only after the admin confirmed going over a product's limit per order.
    pub allow_over_limit: Option<bool>,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Admin: mark order shipped")]
pub struct AdminMarkOrderShippedInput {
    pub order_id: String,
    pub awb_code: Option<String>,
    pub carrier: Option<String>,
    /// When true, creates a Shiprocket shipment (requires SHIPROCKET_* env); ignores awb_code/carrier from input.
    pub shiprocket_book: Option<bool>,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Admin: mark order delivered")]
pub struct AdminMarkOrderDeliveredInput {
    pub order_id: String,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Customer/admin cancel selected order lines")]
pub struct CancelOrderItemsInput {
    pub order_id: String,
    pub order_detail_ids: Vec<String>,
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "Admin: update preferred pickup target timestamp")]
pub struct UpdatePickupTargetInput {
    pub order_id: String,
    pub pickup_target_at: String,
    pub reason: Option<String>,
}

#[derive(Default, Debug, Clone)]
pub struct PickupTargetUpdateResult {
    pub order_id: String,
    pub pickup_target_at: String,
    pub pickup_target_reason: Option<String>,
    pub pickup_target_set_by: Option<String>,
    pub pickup_target_updated_at: String,
}

#[graphql_object]
#[graphql(description = "Updated pickup target metadata")]
impl PickupTargetUpdateResult {
    async fn order_id(&self) -> &String {
        &self.order_id
    }
    async fn pickup_target_at(&self) -> &String {
        &self.pickup_target_at
    }
    async fn pickup_target_reason(&self) -> Option<&String> {
        self.pickup_target_reason.as_ref()
    }
    async fn pickup_target_set_by(&self) -> Option<&String> {
        self.pickup_target_set_by.as_ref()
    }
    async fn pickup_target_updated_at(&self) -> &String {
        &self.pickup_target_updated_at
    }
}
