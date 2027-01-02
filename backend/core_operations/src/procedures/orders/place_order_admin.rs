//! Admin: place a full order on a customer's behalf (phone/in-person sale, etc.).
//!
//! Deliberately mirrors real checkout's COD path exactly — inventory is locked/checked/
//! decremented the same way, order creation, immediate order_state_machine transition to
//! `Paid` (status "confirmed", payment_status "captured"), invoice request, and an
//! `order_placed` order_event — so an admin-placed order joins the same downstream lifecycle
//! (cancel window, shipment-booking eligibility, inventory accounting) as a real order, with
//! the admin acting in place of the customer. The only real differences from real checkout:
//! line items come from the admin directly (not a persisted cart), and there is never a live
//! Razorpay step for either payment method — "prepaid" here means payment already happened
//! outside this system, not "collect it now".

use super::place_order::{
    allocate_discount_across_lines, lock_inventory_row_and_get_available_quantity,
};
use crate::handlers::db_errors::{is_deadlock_status, map_db_error_to_status};
use crate::handlers::idempotency::compute_request_hash;
use crate::handlers::invoices::request_invoice;
use crate::handlers::order_details::create_order_details;
use crate::handlers::order_events::create_order_event;
use crate::handlers::orders::{create_order, order_response};
use crate::handlers::shipping_address::checkout_address;
use crate::handlers::transactions::create_transaction;
use crate::order_state_machine::{self, OrderState};
use core_db_entities::entity::{orders, sea_orm_active_enums::PaymentStatus};
use proto::proto::core::{
    CreateOrderDetailRequest, CreateOrderDetailsRequest, CreateOrderEventRequest,
    CreateOrderRequest, CreateTransactionRequest, OrdersResponse, PlaceOrderAdminRequest,
};
use sea_orm::{
    ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbBackend, EntityTrait, Statement,
    TransactionTrait,
};
use std::collections::HashMap;
use tonic::{Request, Response, Status};

struct Totals {
    gross: i64,
    discount: i64,
    shipping: i64,
    grand: i64,
}

/// Checks everything that needs no database, and adds up the order. Line prices are for the whole
/// line, before the discount.
#[allow(clippy::result_large_err)]
fn checked_totals(req: &PlaceOrderAdminRequest) -> Result<Totals, Status> {
    let payment_method = req.payment_method.trim().to_lowercase();
    if payment_method != "cod" && payment_method != "prepaid" {
        return Err(Status::invalid_argument(
            "payment_method must be \"cod\" or \"prepaid\"",
        ));
    }
    if payment_method == "cod"
        && (req.applied_coupon_id.is_some() || req.applied_coupon_code.is_some())
    {
        return Err(Status::failed_precondition(
            super::place_order::COUPONS_ONLINE_ONLY,
        ));
    }
    if req.line_items.is_empty() {
        return Err(Status::invalid_argument(
            "At least one line item is required",
        ));
    }
    let too_large = || Status::invalid_argument("The order total is too large");
    let mut gross = 0_i64;
    for line in &req.line_items {
        if line.quantity < 1 {
            return Err(Status::invalid_argument("Quantity must be at least 1"));
        }
        if line.price_paise < 0 {
            return Err(Status::invalid_argument("Price must not be negative"));
        }
        gross = gross.checked_add(line.price_paise).ok_or_else(too_large)?;
    }
    let shipping = req.shipping_minor.unwrap_or(0);
    if shipping < 0 {
        return Err(Status::invalid_argument("Shipping must not be negative"));
    }
    let discount = i64::from(req.applied_discount_paise.unwrap_or(0));
    if !(0..=gross).contains(&discount) {
        return Err(Status::invalid_argument(
            "The discount must be between 0 and the items total",
        ));
    }
    let grand = (gross - discount)
        .checked_add(shipping)
        .ok_or_else(too_large)?;
    Ok(Totals {
        gross,
        discount,
        shipping,
        grand,
    })
}

/// Everything that makes one sale different from another.
fn fingerprint(req: &PlaceOrderAdminRequest) -> (String, String) {
    let lines: Vec<_> = req
        .line_items
        .iter()
        .map(|l| (l.variant_id, l.quantity, l.price_paise))
        .collect();
    let json = serde_json::json!({
        "customer": req.user_id, "address": req.shipping_address_id, "lines": lines,
        "payment_method": req.payment_method.trim().to_lowercase(),
        "shipping": req.shipping_minor, "coupon_id": req.applied_coupon_id,
        "coupon": req.applied_coupon_code, "discount": req.applied_discount_paise,
    })
    .to_string();
    (compute_request_hash(&json), json)
}

const OPERATION: &str = "place_order_admin";

/// Takes the key inside the order's own transaction: a second request waits here until the first
/// is saved or undone. Returns the order if the key already made one.
async fn claim_key(
    txn: &DatabaseTransaction,
    req: &PlaceOrderAdminRequest,
    key: &str,
) -> Result<Option<orders::Model>, Status> {
    let (hash, json) = fingerprint(req);
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"INSERT INTO CheckoutAttemptsV2
               (customer_id, operation, request_key, fingerprint, request_json, token, state, receipt, expires_at)
           VALUES (?, ?, ?, ?, ?, ?, 'preparing', ?, UTC_TIMESTAMP(6))
           ON DUPLICATE KEY UPDATE customer_id = customer_id"#,
        [
            req.user_id.into(),
            OPERATION.into(),
            key.into(),
            hash.clone().into(),
            json.into(),
            uuid::Uuid::new_v4().to_string().into(),
            format!("adm_{}", uuid::Uuid::new_v4().simple()).into(),
        ],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT fingerprint, order_id FROM CheckoutAttemptsV2
               WHERE customer_id = ? AND operation = ? AND request_key = ? FOR UPDATE"#,
            [req.user_id.into(), OPERATION.into(), key.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("admin order key was not saved"))?;
    let saved: String = row
        .try_get("", "fingerprint")
        .map_err(map_db_error_to_status)?;
    let order_id: Option<i64> = row
        .try_get("", "order_id")
        .map_err(map_db_error_to_status)?;
    if saved != hash {
        return Err(Status::already_exists(
            "This form already created an order with other details. Check the orders list before creating another",
        ));
    }
    let Some(order_id) = order_id else {
        return Ok(None);
    };
    orders::Entity::find_by_id(order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("The order this key made is missing"))
        .map(Some)
}

/// An `idempotency-key` in the metadata makes it safe to send the same order again, for example
/// after a timeout: the second request gets the order that the first one made.
pub async fn place_order_admin(
    db: &DatabaseConnection,
    request: Request<PlaceOrderAdminRequest>,
) -> Result<Response<OrdersResponse>, Status> {
    let key = match request.metadata().get("idempotency-key") {
        None => None,
        Some(value) => match value.to_str() {
            Ok(key) if (1..=191).contains(&key.len()) => Some(key.to_owned()),
            _ => {
                return Err(Status::invalid_argument(
                    "idempotency key must contain 1..191 bytes",
                ))
            }
        },
    };
    let req = request.into_inner();
    checked_totals(&req)?;
    let mut attempt = 0;
    loop {
        let txn = db
            .begin()
            .await
            .map_err(|e| Status::internal(format!("failed to begin place_order_admin txn: {e}")))?;
        match place_order_admin_once(&txn, &req, key.as_deref()).await {
            Ok(response) => {
                txn.commit().await.map_err(|e| {
                    Status::internal(format!("failed to commit place_order_admin txn: {e}"))
                })?;
                return Ok(response);
            }
            Err(e) => {
                txn.rollback().await.ok();
                if attempt < crate::DEADLOCK_MAX_RETRIES && is_deadlock_status(&e) {
                    attempt += 1;
                    continue;
                }
                return Err(e);
            }
        }
    }
}

async fn place_order_admin_once(
    txn: &DatabaseTransaction,
    req: &PlaceOrderAdminRequest,
    key: Option<&str>,
) -> Result<Response<OrdersResponse>, Status> {
    let user_id = req.user_id;
    if let Some(key) = key {
        if let Some(order) = claim_key(txn, req, key).await? {
            return Ok(Response::new(OrdersResponse {
                items: vec![order_response::from_model(&order)],
            }));
        }
    }
    checkout_address(txn, req.shipping_address_id, user_id).await?;
    if !req.allow_over_limit {
        let quantities: Vec<_> = req
            .line_items
            .iter()
            .map(|line| (line.variant_id, line.quantity))
            .collect();
        crate::order_limits::check_order(txn, &quantities).await?;
    }
    let response = place_order_admin_in(txn, req.clone()).await?;
    if let (Some(key), Some(order)) = (key, response.get_ref().items.first()) {
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE CheckoutAttemptsV2
               SET state = 'completed', order_id = ?, updated_at = UTC_TIMESTAMP(6)
               WHERE customer_id = ? AND operation = ? AND request_key = ?"#,
            [
                order.order_id.into(),
                user_id.into(),
                OPERATION.into(),
                key.to_owned().into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    }
    Ok(response)
}

/// The same, inside the caller's transaction, for callers that have to save something together
/// with the order. The caller commits, and has checked that the address may be used.
pub async fn place_order_admin_in(
    txn: &DatabaseTransaction,
    req: PlaceOrderAdminRequest,
) -> Result<Response<OrdersResponse>, Status> {
    let totals = checked_totals(&req)?;
    let normalized_payment_method = req.payment_method.trim().to_lowercase();
    let grand_total_paise = totals.grand;

    // Same starting status real checkout uses — it never stays there; the transition below
    // immediately moves it to "confirmed" in the same transaction.
    let pending_status_id = order_state_machine::get_status_id(txn, "active_sale")
        .await
        .map_err(|e| Status::internal(e.to_string()))?
        .or(order_state_machine::get_status_id(txn, "pending")
            .await
            .map_err(|e| Status::internal(e.to_string()))?)
        .ok_or_else(|| Status::internal("OrderStatus 'active_sale' not found"))?;

    let created_order = create_order(
        txn,
        Request::new(CreateOrderRequest {
            user_id: req.user_id,
            shipping_address_id: req.shipping_address_id,
            status_id: pending_status_id,
            total_amount_paise: grand_total_paise,
            subtotal_minor: Some(totals.gross),
            shipping_minor: Some(totals.shipping),
            tax_total_minor: Some(0),
            discount_total_minor: req.applied_discount_paise.map(i64::from),
            grand_total_minor: Some(grand_total_paise),
            applied_coupon_id: req.applied_coupon_id,
            applied_coupon_code: req.applied_coupon_code.clone(),
            applied_discount_paise: req.applied_discount_paise,
            payment_method: normalized_payment_method.clone(),
        }),
    )
    .await?
    .into_inner()
    .items
    .into_iter()
    .next()
    .ok_or_else(|| Status::internal("create_order returned no order"))?;

    let order_id = created_order.order_id;

    // Each line is saved at what was paid for it, so cancelling one item refunds the right amount.
    let gross_lines: Vec<i64> = req.line_items.iter().map(|l| l.price_paise).collect();
    let discounts = allocate_discount_across_lines(&gross_lines, totals.discount);
    let mut line_items = Vec::with_capacity(req.line_items.len());
    for (l, discount) in req.line_items.iter().zip(discounts) {
        let discount_minor = i32::try_from(discount)
            .map_err(|_| Status::invalid_argument("The discount is too large"))?;
        line_items.push(CreateOrderDetailRequest {
            order_id,
            variant_id: l.variant_id,
            quantity: l.quantity,
            price_paise: l.price_paise - discount,
            unit_price_minor: None,
            discount_minor: (totals.discount > 0).then_some(discount_minor),
            tax_minor: None,
            sku: None,
            title: None,
        });
    }

    create_order_details(
        txn,
        Request::new(CreateOrderDetailsRequest {
            order_details: line_items,
        }),
    )
    .await?;

    // Reserve inventory the same way real checkout does: lock each variant's row, verify
    // enough stock is available, then decrement — all inside this transaction, so a failure
    // here (or later) rolls the whole order back. Rows are locked in sorted VariantID order to
    // match place_order's deadlock-avoidance convention.
    let mut variant_quantity_map: HashMap<i64, i64> = HashMap::new();
    for line in &req.line_items {
        let total = variant_quantity_map.entry(line.variant_id).or_insert(0);
        *total = total
            .checked_add(line.quantity)
            .ok_or_else(|| Status::invalid_argument("The quantity is too large"))?;
    }
    let mut variant_ids_sorted: Vec<i64> = variant_quantity_map.keys().copied().collect();
    variant_ids_sorted.sort_unstable();
    for variant_id in variant_ids_sorted {
        let qty = variant_quantity_map[&variant_id];
        let quantity_available =
            lock_inventory_row_and_get_available_quantity(txn, variant_id).await?;
        if quantity_available < qty {
            crate::observability::record_inventory_update_failure_total();
            return Err(Status::failed_precondition(format!(
                "Insufficient stock for variant {} (need {}, available {})",
                variant_id, qty, quantity_available
            )));
        }
        let result = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Inventory
                   SET QuantityAvailable = QuantityAvailable - ?
                   WHERE VariantID = ?"#,
                [qty.into(), variant_id.into()],
            ))
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        if result.rows_affected() == 0 {
            crate::observability::record_inventory_update_failure_total();
            return Err(Status::failed_precondition(format!(
                "No inventory row exists for variant {}",
                variant_id
            )));
        }
        if result.rows_affected() > 1 {
            crate::observability::record_inventory_update_failure_total();
            return Err(Status::internal(format!(
                "Inventory data corruption: reserve update touched {} rows for variant {}",
                result.rows_affected(),
                variant_id
            )));
        }
    }

    // Both payment methods are treated as already settled — no live Razorpay step here, ever.
    order_state_machine::transition_order_status(
        txn,
        order_id,
        OrderState::Paid,
        "admin_order_placed",
        "admin",
        Some("Order placed by admin on behalf of customer"),
        Some(PaymentStatus::Captured),
    )
    .await?;

    request_invoice(txn, order_id, "admin_order_confirmed").await?;

    // Admin-placed orders are treated as already-settled immediately above (never go through
    // place_order's COD branch or the Razorpay finalize_order_paid path), so they need their
    // own transaction entry too — otherwise this ledger would silently miss every admin sale.
    // Safe unconditionally: order_id is freshly created a few lines above, so this can't run
    // twice for the same order.
    let _ = create_transaction(
        txn,
        Request::new(CreateTransactionRequest {
            user_id: req.user_id,
            amount_paise: grand_total_paise,
            r#type: format!("admin_{normalized_payment_method}_payment"),
        }),
    )
    .await?;

    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id,
            event_type: "order_placed".to_string(),
            from_status: None,
            to_status: Some("confirmed".to_string()),
            actor_type: "admin".to_string(),
            message: Some(format!(
                "Order {order_id} placed by admin on behalf of customer"
            )),
        }),
    )
    .await;

    Ok(Response::new(OrdersResponse {
        items: vec![created_order],
    }))
}
