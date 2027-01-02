use crate::cancellation_saga;
use crate::handlers::db_errors::{is_deadlock_status, map_db_error_to_status};
use crate::handlers::order_events::create_order_event;
use crate::handlers::outbox::{enqueue_admin_alert, enqueue_admin_alert_required};
use crate::integrations::shiprocket;
use crate::integrations::shiprocket_status::may_stay_unresolved;
use crate::money::paise_to_decimal;
use crate::notifications::admin_alert::AdminAlert;
use crate::order_state_machine;
use chrono::{DateTime, Duration, Utc};
use core_db_entities::entity::orders;
use proto::proto::core::CreateOrderEventRequest;
use sea_orm::{
    sea_query::LockType, ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbBackend,
    EntityTrait, QuerySelect, Statement, TransactionTrait,
};
use serde_json::Value;
use tonic::{Request, Status as TonicStatus};
use tracing::{info, warn};

/// Shiprocket took the cancellation, but has not confirmed it. Nothing is refunded until it does.
const CANCEL_REQUESTED: &str = "cancel_requested";

/// The parcel has a tracking number, but Shiprocket did not accept the pickup request yet.
pub(crate) const PICKUP_PENDING: &str = "pickup_pending";

#[derive(Debug, Clone)]
pub struct ShipmentLogisticsRecord {
    pub shipment_id: i64,
    pub order_id: i64,
    pub shiprocket_order_id: Option<String>,
    pub shiprocket_external_order_id: Option<String>,
    pub shipment_status: Option<String>,
    pub awb_code: Option<String>,
    pub carrier: Option<String>,
    pub selected_courier_id: Option<i64>,
    pub selected_courier_name: Option<String>,
    pub quoted_shipping_cost: Option<i64>,
    pub pickup_scheduled_for: Option<DateTime<Utc>>,
    pub logistics_status: Option<String>,
    pub can_customer_cancel: bool,
    pub shiprocket_status_id: Option<i32>,
    pub razorpay_refund_id: Option<String>,
    pub refund_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BookingValidation {
    pub order_id: i64,
    pub payment_method: String,
    pub order_status_name: String,
    pub earliest_booking_at: DateTime<Utc>,
    pub pickup_target_at: DateTime<Utc>,
}

fn bool_to_i32(value: bool) -> i32 {
    if value {
        1
    } else {
        0
    }
}

pub(crate) fn shipment_cancel_allowed_for_status(logistics_status: Option<&str>) -> bool {
    matches!(
        logistics_status.unwrap_or("quote_selected"),
        "quote_selected" | "ready_to_ship" | "pickup_scheduled" | "booked" | PICKUP_PENDING
    )
}

fn parse_dt_utc(row: &sea_orm::QueryResult, column: &str) -> Option<DateTime<Utc>> {
    row.try_get("", column).ok()
}

fn parse_bool_like(row: &sea_orm::QueryResult, column: &str) -> bool {
    row.try_get::<i8>("", column)
        .map(|v| v != 0)
        .or_else(|_| row.try_get::<bool>("", column))
        .unwrap_or(false)
}

fn shipment_is_fully_booked(shipment: &ShipmentLogisticsRecord) -> bool {
    shipment.awb_code.is_some() && shipment.shiprocket_order_id.is_some()
}

fn has_non_empty_ref(value: Option<&str>) -> bool {
    value.map(|v| !v.trim().is_empty()).unwrap_or(false)
}

fn shipment_has_provider_booking_reference(shipment: &ShipmentLogisticsRecord) -> bool {
    has_non_empty_ref(shipment.shiprocket_order_id.as_deref())
        || has_non_empty_ref(shipment.shiprocket_external_order_id.as_deref())
        || has_non_empty_ref(shipment.awb_code.as_deref())
}

fn shipment_booking_claimable(
    logistics_status: Option<&str>,
    order_updated_at: DateTime<Utc>,
    stale_before: DateTime<Utc>,
) -> bool {
    match logistics_status.unwrap_or_default() {
        "booking_pending" | "booking_failed" | "booking_claimed" | "booking_persist_pending" => {
            true
        }
        "booking_in_progress" => order_updated_at < stale_before,
        _ => false,
    }
}

async fn upsert_booking_intent(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<i64, TonicStatus> {
    if let Some(existing) = load_shipment_for_order(txn, order_id, true).await? {
        if shipment_is_fully_booked(&existing) {
            return Err(TonicStatus::failed_precondition(
                "Shipment already created for this order",
            ));
        }
        if matches!(
            existing.logistics_status.as_deref(),
            Some("booking_claimed" | "booking_in_progress" | "booking_persist_pending")
        ) {
            // Another run may still be talking to Shiprocket.
            return Ok(existing.shipment_id);
        }
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Shipments
               SET logistics_status = 'booking_pending',
                   shipment_status = 'pending',
                   can_customer_cancel = 1
               WHERE shipment_id = ?"#,
            [existing.shipment_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
        return Ok(existing.shipment_id);
    }

    let insert_result = txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"INSERT INTO Shipments (
                   order_id,
                   shiprocket_order_id,
                   shiprocket_external_order_id,
                   awb_code,
                   carrier,
                   selected_courier_id,
                   selected_courier_name,
                   quoted_shipping_cost,
                   quoted_shipping_quote_payload,
                   shiprocket_status_id,
                   shiprocket_status_label,
                   shipment_status,
                   tracking_events,
                   created_at,
                   delivered_at,
                   pickup_scheduled_for,
                   logistics_status,
                   can_customer_cancel,
                   razorpay_refund_id,
                   refund_status,
                   refund_initiated_at
               ) VALUES (?, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 'pending', NULL, UTC_TIMESTAMP(), NULL, NULL, 'booking_pending', 1, NULL, NULL, NULL)"#,
            [order_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    i64::try_from(insert_result.last_insert_id())
        .map_err(|_| TonicStatus::internal("shipment id overflow"))
}

pub async fn validate_order_can_be_booked(
    txn: &DatabaseTransaction,
    order_id: i64,
    now: DateTime<Utc>,
    for_update: bool,
) -> Result<BookingValidation, TonicStatus> {
    let cancel_window_hours = crate::order_policy::cancel_window_hours();
    let pickup_delay_hours = crate::order_policy::pickup_delay_hours();
    let sql = if for_update {
        r#"SELECT o.OrderID,
                  s.StatusName AS order_status_name,
                  LOWER(COALESCE(o.payment_method, 'prepaid')) AS payment_method,
                  COALESCE(o.payment_status, 'pending') AS payment_status,
                  o.fulfillment_status,
                  COALESCE(o.earliest_booking_at, COALESCE(o.cancel_window_ends_at, DATE_ADD(o.created_at, INTERVAL ? HOUR))) AS earliest_booking_at,
                  COALESCE(o.pickup_target_at, DATE_ADD(o.created_at, INTERVAL ? HOUR)) AS pickup_target_at,
                  EXISTS (
                      SELECT 1
                      FROM OrderDetails od
                      WHERE od.OrderID = o.OrderID
                        AND od.item_status = 'active'
                  ) AS has_active_items
           FROM Orders o
           JOIN OrderStatus s ON s.StatusID = o.StatusID
           WHERE o.OrderID = ?
           LIMIT 1
           FOR UPDATE"#
    } else {
        r#"SELECT o.OrderID,
                  s.StatusName AS order_status_name,
                  LOWER(COALESCE(o.payment_method, 'prepaid')) AS payment_method,
                  COALESCE(o.payment_status, 'pending') AS payment_status,
                  o.fulfillment_status,
                  COALESCE(o.earliest_booking_at, COALESCE(o.cancel_window_ends_at, DATE_ADD(o.created_at, INTERVAL ? HOUR))) AS earliest_booking_at,
                  COALESCE(o.pickup_target_at, DATE_ADD(o.created_at, INTERVAL ? HOUR)) AS pickup_target_at,
                  EXISTS (
                      SELECT 1
                      FROM OrderDetails od
                      WHERE od.OrderID = o.OrderID
                        AND od.item_status = 'active'
                  ) AS has_active_items
           FROM Orders o
           JOIN OrderStatus s ON s.StatusID = o.StatusID
           WHERE o.OrderID = ?
           LIMIT 1"#
    };

    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            sql,
            [
                cancel_window_hours.into(),
                pickup_delay_hours.into(),
                order_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found(format!("Order {} not found", order_id)))?;

    let order_status_name: String = row
        .try_get("", "order_status_name")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let payment_method: String = row
        .try_get("", "payment_method")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let payment_status: String = row
        .try_get("", "payment_status")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let fulfillment_status: String = row
        .try_get("", "fulfillment_status")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let earliest_booking_at: DateTime<Utc> = row
        .try_get("", "earliest_booking_at")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let pickup_target_at: DateTime<Utc> = row
        .try_get("", "pickup_target_at")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;
    let has_active_items = parse_bool_like(&row, "has_active_items");

    if !fulfillment_status.eq_ignore_ascii_case("not_created") {
        return Err(TonicStatus::failed_precondition(
            "Shipment already created for this order",
        ));
    }
    if order_is_closed(&order_status_name) || order_status_name == "cancel_pending_logistics" {
        return Err(TonicStatus::failed_precondition(
            "Cancelled orders cannot be booked",
        ));
    }
    if order_status_name == "needs_review" {
        return Err(TonicStatus::failed_precondition(
            "The payment for this order is being checked, so it cannot be booked yet",
        ));
    }
    if !has_active_items {
        return Err(TonicStatus::failed_precondition(
            "No active line items available for shipment booking",
        ));
    }
    if !crate::order_policy::is_booking_open(now, earliest_booking_at) {
        return Err(TonicStatus::failed_precondition(
            "Booking window has not opened for this order",
        ));
    }

    if !payment_method.eq_ignore_ascii_case("cod")
        && !payment_status.eq_ignore_ascii_case("captured")
    {
        return Err(TonicStatus::failed_precondition(
            "Prepaid order is not captured and cannot be booked",
        ));
    }
    if payment_method.eq_ignore_ascii_case("cod")
        && !order_state_machine::is_waiting_to_ship(&order_status_name)
    {
        return Err(TonicStatus::failed_precondition(
            "COD order is not in a bookable state",
        ));
    }

    if let Some(existing) = load_shipment_for_order(txn, order_id, for_update).await? {
        if shipment_is_fully_booked(&existing) {
            return Err(TonicStatus::failed_precondition(
                "Shipment already created for this order",
            ));
        }
    }

    Ok(BookingValidation {
        order_id,
        payment_method,
        order_status_name,
        earliest_booking_at,
        pickup_target_at,
    })
}

/// Takes a plain `&DatabaseConnection` rather than a `&DatabaseTransaction` deliberately: this
/// function makes an outbound Shiprocket quote call (`best_courier_quote_for_checkout`, up to
/// 90s) between its read and its write. Neither the read nor the write needs to be part of a
/// larger caller-held transaction — each is a single, self-contained statement — so giving it
/// its own connection means callers never hold a pooled DB connection open across the external
/// call by routing it through an already-open transaction of their own.
async fn recompute_cod_payable_before_booking(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<(), TonicStatus> {
    let row = db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT o.payment_method,
                      o.shipping_charge_minor,
                      o.shipping_minor,
                      sa.PostalCode AS postal_code,
                      CAST(COALESCE(SUM(CASE WHEN od.item_status = 'active' THEN od.line_total_minor ELSE 0 END), 0) AS SIGNED) AS active_items_minor,
                      CAST(COALESCE(SUM(CASE WHEN od.item_status = 'active' THEN GREATEST(od.Quantity, 1) ELSE 0 END), 0) AS SIGNED) AS active_qty
               FROM Orders o
               JOIN ShippingAddresses sa ON sa.ShippingAddressID = o.ShippingAddressID
               LEFT JOIN OrderDetails od ON od.OrderID = o.OrderID
               WHERE o.OrderID = ?
               GROUP BY o.OrderID, o.payment_method, o.shipping_charge_minor, o.shipping_minor, sa.PostalCode"#,
            [order_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    let Some(row) = row else {
        return Ok(());
    };
    // A value that cannot be read must stop the booking. Defaulting it to 0 would overwrite the
    // customer's total with a wrong amount.
    let unreadable = |e: sea_orm::DbErr| TonicStatus::internal(e.to_string());
    let payment_method: String = row
        .try_get::<Option<String>>("", "payment_method")
        .map_err(unreadable)?
        .unwrap_or_default();
    if !payment_method.trim().eq_ignore_ascii_case("cod") {
        return Ok(());
    }

    let active_items_minor: i64 = row
        .try_get::<i64>("", "active_items_minor")
        .map_err(unreadable)?
        .max(0);
    let active_qty: i64 = row
        .try_get::<i64>("", "active_qty")
        .map_err(unreadable)?
        .max(0);
    let postcode: String = row
        .try_get::<Option<String>>("", "postal_code")
        .map_err(unreadable)?
        .unwrap_or_default();
    let prior_shipping_minor: i64 = row
        .try_get::<Option<i64>>("", "shipping_charge_minor")
        .map_err(unreadable)?
        .or(row
            .try_get::<Option<i64>>("", "shipping_minor")
            .map_err(unreadable)?)
        .unwrap_or(0)
        .max(0);

    let threshold = crate::order_policy::free_shipping_threshold_minor();
    let recomputed_shipping_minor = if active_items_minor >= threshold {
        0
    } else {
        match shiprocket::best_courier_quote_for_checkout(
            postcode.trim(),
            active_items_minor,
            active_qty.max(1),
        )
        .await
        {
            Ok(Some(quote)) => quote.shipping_amount_minor.max(0),
            Ok(None) | Err(_) => prior_shipping_minor,
        }
    };
    let recomputed_grand_total_minor = active_items_minor.saturating_add(recomputed_shipping_minor);

    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE Orders
           SET items_total_minor_after_discount = ?,
               shipping_charge_minor = ?,
               shipping_minor = ?,
               grand_total_minor = ?,
               TotalAmount = ?,
               updated_at = UTC_TIMESTAMP()
           WHERE OrderID = ?"#,
        [
            active_items_minor.into(),
            recomputed_shipping_minor.into(),
            recomputed_shipping_minor.into(),
            recomputed_grand_total_minor.into(),
            paise_to_decimal(recomputed_grand_total_minor).into(),
            order_id.into(),
        ],
    ))
    .await
    .map_err(map_db_error_to_status)?;

    Ok(())
}

pub async fn upsert_quote_selection(
    txn: &DatabaseTransaction,
    order_id: i64,
    selected_courier_id: i64,
    selected_courier_name: &str,
    quoted_shipping_cost: i64,
    quote_payload: &Value,
) -> Result<(), TonicStatus> {
    let existing = load_shipment_for_order(txn, order_id, false).await?;
    if let Some(row) = existing {
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Shipments
               SET carrier = ?,
                   selected_courier_id = ?,
                   selected_courier_name = ?,
                   quoted_shipping_cost = ?,
                   quoted_shipping_quote_payload = ?,
                   logistics_status = 'quote_selected',
                   can_customer_cancel = 1
               WHERE shipment_id = ?"#,
            [
                selected_courier_name.into(),
                selected_courier_id.into(),
                selected_courier_name.into(),
                quoted_shipping_cost.into(),
                quote_payload.to_string().into(),
                row.shipment_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
        return Ok(());
    }

    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"INSERT INTO Shipments (
               order_id,
               shiprocket_order_id,
               shiprocket_external_order_id,
               awb_code,
               carrier,
               selected_courier_id,
               selected_courier_name,
               quoted_shipping_cost,
               quoted_shipping_quote_payload,
               shiprocket_status_id,
               shiprocket_status_label,
               shipment_status,
               tracking_events,
               created_at,
               delivered_at,
               pickup_scheduled_for,
               logistics_status,
               can_customer_cancel,
               razorpay_refund_id,
               refund_status,
               refund_initiated_at
           ) VALUES (?, NULL, NULL, NULL, ?, ?, ?, ?, ?, NULL, NULL, 'pending', NULL, UTC_TIMESTAMP(), NULL, NULL, 'quote_selected', 1, NULL, NULL, NULL)"#,
        [
            order_id.into(),
            selected_courier_name.into(),
            selected_courier_id.into(),
            selected_courier_name.into(),
            quoted_shipping_cost.into(),
            quote_payload.to_string().into(),
        ],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

pub async fn load_shipment_for_order(
    txn: &DatabaseTransaction,
    order_id: i64,
    for_update: bool,
) -> Result<Option<ShipmentLogisticsRecord>, TonicStatus> {
    let sql = if for_update {
        r#"SELECT shipment_id,
                  order_id,
                  shiprocket_order_id,
                  shiprocket_external_order_id,
                  shipment_status,
                  awb_code,
                  carrier,
                  selected_courier_id,
                  selected_courier_name,
                  quoted_shipping_cost,
                  pickup_scheduled_for,
                  logistics_status,
                  can_customer_cancel,
                  shiprocket_status_id,
                  razorpay_refund_id,
                  refund_status
           FROM Shipments
           WHERE order_id = ?
           ORDER BY shipment_id DESC
           LIMIT 1
           FOR UPDATE"#
    } else {
        r#"SELECT shipment_id,
                  order_id,
                  shiprocket_order_id,
                  shiprocket_external_order_id,
                  shipment_status,
                  awb_code,
                  carrier,
                  selected_courier_id,
                  selected_courier_name,
                  quoted_shipping_cost,
                  pickup_scheduled_for,
                  logistics_status,
                  can_customer_cancel,
                  shiprocket_status_id,
                  razorpay_refund_id,
                  refund_status
           FROM Shipments
           WHERE order_id = ?
           ORDER BY shipment_id DESC
           LIMIT 1"#
    };
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            sql,
            [order_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let Some(row) = row else { return Ok(None) };
    Ok(Some(ShipmentLogisticsRecord {
        shipment_id: row
            .try_get("", "shipment_id")
            .map_err(map_db_error_to_status)?,
        order_id: row
            .try_get("", "order_id")
            .map_err(map_db_error_to_status)?,
        shiprocket_order_id: row.try_get("", "shiprocket_order_id").ok(),
        shiprocket_external_order_id: row.try_get("", "shiprocket_external_order_id").ok(),
        shipment_status: row.try_get("", "shipment_status").ok(),
        awb_code: row.try_get("", "awb_code").ok(),
        carrier: row.try_get("", "carrier").ok(),
        selected_courier_id: row.try_get("", "selected_courier_id").ok(),
        selected_courier_name: row.try_get("", "selected_courier_name").ok(),
        quoted_shipping_cost: row.try_get("", "quoted_shipping_cost").ok(),
        pickup_scheduled_for: parse_dt_utc(&row, "pickup_scheduled_for"),
        logistics_status: row.try_get("", "logistics_status").ok(),
        can_customer_cancel: row
            .try_get::<i8>("", "can_customer_cancel")
            .map(|v| v != 0)
            .or_else(|_| row.try_get::<bool>("", "can_customer_cancel"))
            .unwrap_or(true),
        shiprocket_status_id: row.try_get("", "shiprocket_status_id").ok(),
        razorpay_refund_id: row.try_get("", "razorpay_refund_id").ok(),
        refund_status: row.try_get("", "refund_status").ok(),
    }))
}

/// True while a booking may be talking to Shiprocket or still has to save what it got. The caller
/// must hold the lock on the order: a booking takes the same lock before it starts.
pub async fn booking_in_progress(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<bool, TonicStatus> {
    let shipment = load_shipment_for_order(txn, order_id, true).await?;
    Ok(shipment.is_some_and(|s| {
        matches!(
            s.logistics_status.as_deref(),
            Some("booking_in_progress" | "booking_persist_pending")
        )
    }))
}

pub(crate) async fn lock_order_status(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<String, TonicStatus> {
    let order = orders::Entity::find_by_id(order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found(format!("Order {order_id} not found")))?;
    Ok(order_state_machine::get_status_name(txn, order.status_id)
        .await?
        .unwrap_or_default())
}

pub(crate) fn order_is_closed(status_name: &str) -> bool {
    matches!(status_name, "cancelled" | "refunded")
}

/// If the order must not ship any more, ends its booking: what Shiprocket already has goes to the
/// cancel worker. Returns whether it did.
async fn stop_booking_if_order_closed(
    txn: &DatabaseTransaction,
    order_id: i64,
    order_status: &str,
) -> Result<bool, TonicStatus> {
    if !order_is_closed(order_status) && order_status != "cancel_pending_logistics" {
        return Ok(false);
    }
    let Some(shipment) = load_shipment_for_order(txn, order_id, true).await? else {
        return Ok(false);
    };
    let next = if shipment_has_provider_booking_reference(&shipment) {
        "cancel_pending_logistics"
    } else {
        "cancelled"
    };
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE Shipments SET logistics_status = ? WHERE shipment_id = ?",
        [next.into(), shipment.shipment_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    warn!(
        order_id,
        order_status, next, "the order was closed, so its booking was stopped"
    );
    Ok(true)
}

pub async fn ensure_shiprocket_booking_for_paid_order(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    validate_order_can_be_booked(txn, order_id, Utc::now(), true).await?;
    if let Some(existing) = load_shipment_for_order(txn, order_id, true).await? {
        if shipment_is_fully_booked(&existing) {
            return Ok(());
        }
    }
    upsert_booking_intent(txn, order_id).await?;
    Ok(())
}

const BOOKING_FAILED: &str = "shipment_booking_failed";
const PICKUP_FAILED: &str = "pickup_request_failed";
const SENT_TO_SHIPROCKET: &str = "shipment_sent_to_courier";
const CANCEL_BY_HAND: &str = "shipment_cancel_by_hand";
const CANCEL_FAILED: &str = "shipment_cancel_failed";
/// When the courier began to report a status that it may never follow up.
pub(crate) const COURIER_WAITING: &str = "courier_waiting";
const ALERT_AFTER_FAILURES: i64 = 3;

pub(crate) async fn record_event(
    txn: &DatabaseTransaction,
    order_id: i64,
    event_type: &str,
    message: &str,
) -> Result<(), TonicStatus> {
    let event = CreateOrderEventRequest {
        order_id,
        event_type: event_type.to_string(),
        from_status: None,
        to_status: None,
        actor_type: "system".to_string(),
        message: Some(message.to_string()),
    };
    create_order_event(txn, Request::new(event)).await?;
    Ok(())
}

pub(crate) async fn count_events(
    txn: &DatabaseTransaction,
    order_id: i64,
    event_type: &str,
) -> Result<i64, TonicStatus> {
    txn.query_one_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "SELECT COUNT(*) AS n FROM OrderEvents WHERE order_id = ? AND event_type = ?",
        [order_id.into(), event_type.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?
    .ok_or_else(|| TonicStatus::internal("event count returned no row"))?
    .try_get("", "n")
    .map_err(map_db_error_to_status)
}

pub(crate) async fn alert_shipment_problem(
    txn: &DatabaseTransaction,
    order_id: i64,
    status: &str,
    awb: &str,
    advice: &str,
) -> Result<(), TonicStatus> {
    let order = orders::Entity::find_by_id(order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found(format!("Order {order_id} not found")))?;
    let alert = AdminAlert::ShipmentProblem {
        status: status.to_string(),
        awb: awb.to_string(),
        advice: advice.to_string(),
    };
    enqueue_admin_alert_required(txn, order_id, order.user_id, &alert).await
}

/// Whether an item was cancelled after the order was last sent to Shiprocket. The minute covers
/// rounded and slightly different clocks; sending the same items again changes nothing.
async fn items_cancelled_since_sent(
    txn: &DatabaseTransaction,
    shipment: &ShipmentLogisticsRecord,
) -> Result<bool, TonicStatus> {
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT 1
               FROM OrderDetails od
               WHERE od.OrderID = ?
                 AND od.item_status = 'cancelled'
                 AND od.cancelled_at >= DATE_SUB(COALESCE(
                     (SELECT MAX(e.created_at) FROM OrderEvents e
                      WHERE e.order_id = od.OrderID AND e.event_type = ?),
                     (SELECT s.created_at FROM Shipments s WHERE s.shipment_id = ?)
                 ), INTERVAL 1 MINUTE)
               LIMIT 1"#,
            [
                shipment.order_id.into(),
                SENT_TO_SHIPROCKET.into(),
                shipment.shipment_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    Ok(row.is_some())
}

/// Talks to Shiprocket in steps that can each be repeated, and saves its numbers after the first
/// one. A later try continues with the same Shiprocket order.
async fn book_with_shiprocket(
    db: &DatabaseConnection,
    shipment: &ShipmentLogisticsRecord,
) -> Result<shiprocket::ShiprocketBooking, TonicStatus> {
    let order_id = shipment.order_id;
    let provider = |e: shiprocket::ShiprocketError| TonicStatus::unavailable(e.to_string());

    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    let items_changed = items_cancelled_since_sent(&txn, shipment).await?;
    txn.commit().await.map_err(map_db_error_to_status)?;

    let saved = shipment
        .shiprocket_order_id
        .clone()
        .filter(|id| !id.trim().is_empty());
    let sent = match saved {
        Some(shipment_id) => shiprocket::ShiprocketOrderRef {
            shipment_id,
            order_id: shipment.shiprocket_external_order_id.clone(),
        },
        None => {
            let sent = shiprocket::create_shiprocket_order(db, order_id)
                .await
                .map_err(provider)?;
            let txn = db.begin().await.map_err(map_db_error_to_status)?;
            // Saving the event also locks the order, so take that lock first, as cancelling does.
            lock_order_status(&txn, order_id).await?;
            txn.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET shiprocket_order_id = ?, shiprocket_external_order_id = ?
                   WHERE shipment_id = ?"#,
                [
                    sent.shipment_id.clone().into(),
                    sent.order_id.clone().into(),
                    shipment.shipment_id.into(),
                ],
            ))
            .await
            .map_err(map_db_error_to_status)?;
            // If this returned an older order, its items may still have to be updated below.
            if !items_changed {
                record_event(
                    &txn,
                    order_id,
                    SENT_TO_SHIPROCKET,
                    "Order sent to Shiprocket",
                )
                .await?;
            }
            txn.commit().await.map_err(map_db_error_to_status)?;
            sent
        }
    };

    // An earlier try may have got a tracking number without us seeing the answer. Shiprocket
    // refuses to assign a second one.
    if let Some(booking) = shiprocket::find_assigned_awb(&sent)
        .await
        .map_err(provider)?
    {
        if items_changed {
            let txn = db.begin().await.map_err(map_db_error_to_status)?;
            alert_shipment_problem(
                &txn,
                order_id,
                "Parcel booked with cancelled items",
                &booking.awb_code,
                "An item was cancelled after Shiprocket had booked this parcel, so its items and \
                 cash amount are out of date. Correct them in Shiprocket before the pickup.",
            )
            .await?;
            txn.commit().await.map_err(map_db_error_to_status)?;
        }
        return Ok(booking);
    }

    if items_changed {
        shiprocket::update_shiprocket_order(db, order_id)
            .await
            .map_err(provider)?;
        let txn = db.begin().await.map_err(map_db_error_to_status)?;
        record_event(
            &txn,
            order_id,
            SENT_TO_SHIPROCKET,
            "Items updated at Shiprocket",
        )
        .await?;
        txn.commit().await.map_err(map_db_error_to_status)?;
    }
    shiprocket::assign_awb(db, order_id, &sent, shipment.selected_courier_id)
        .await
        .map_err(provider)
}

/// Puts the booking back for a later try, each after a longer wait, and tells an admin once.
async fn record_booking_failure(
    db: &DatabaseConnection,
    order_id: i64,
    error: &str,
) -> Result<(), TonicStatus> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    lock_order_status(&txn, order_id).await?;
    let waiting = txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Shipments
               SET logistics_status = 'booking_failed'
               WHERE order_id = ?
                 AND logistics_status IN ('booking_claimed', 'booking_in_progress')"#,
            [order_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    if waiting.rows_affected() == 0 {
        // Cancelled meanwhile, or booked and only waiting to be saved.
        return txn.commit().await.map_err(map_db_error_to_status);
    }
    record_event(&txn, order_id, BOOKING_FAILED, error).await?;
    if count_events(&txn, order_id, BOOKING_FAILED).await? == ALERT_AFTER_FAILURES {
        alert_shipment_problem(
            &txn,
            order_id,
            "Courier booking failed",
            "",
            &format!(
                "We tried {ALERT_AFTER_FAILURES} times and the order got no tracking number. The \
                 last answer was: {error}. Check your Shiprocket wallet and the order. We keep \
                 trying, at most every 6 hours."
            ),
        )
        .await?;
    }
    txn.commit().await.map_err(map_db_error_to_status)
}

pub async fn process_booking_intent(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<bool, TonicStatus> {
    let prep_txn = db.begin().await.map_err(map_db_error_to_status)?;
    // The order first, then the shipment: cancelling locks them in the same order.
    let order_status = lock_order_status(&prep_txn, order_id).await?;
    if stop_booking_if_order_closed(&prep_txn, order_id, &order_status).await? {
        prep_txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(false);
    }
    let existing_shipment = load_shipment_for_order(&prep_txn, order_id, true).await?;
    if let Some(existing) = existing_shipment.as_ref() {
        if shipment_is_fully_booked(existing) {
            let booked = if existing.pickup_scheduled_for.is_some() {
                "booked"
            } else {
                PICKUP_PENDING
            };
            if existing.logistics_status.as_deref() != Some(booked) {
                prep_txn
                    .execute_raw(Statement::from_sql_and_values(
                        DbBackend::MySql,
                        "UPDATE Orders SET fulfillment_status = 'booked', updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
                        [order_id.into()],
                    ))
                    .await
                    .map_err(map_db_error_to_status)?;
                prep_txn
                    .execute_raw(Statement::from_sql_and_values(
                        DbBackend::MySql,
                        "UPDATE Shipments SET logistics_status = ?, can_customer_cancel = ? WHERE shipment_id = ?",
                        [
                            booked.into(),
                            bool_to_i32(shipment_cancel_allowed_for_status(Some(booked))).into(),
                            existing.shipment_id.into(),
                        ],
                    ))
                    .await
                    .map_err(map_db_error_to_status)?;
                prep_txn.commit().await.map_err(map_db_error_to_status)?;
                return Ok(true);
            }
            prep_txn.commit().await.map_err(map_db_error_to_status)?;
            return Ok(false);
        }
    }

    let validation = validate_order_can_be_booked(&prep_txn, order_id, Utc::now(), true).await?;
    let is_cod = validation.payment_method.eq_ignore_ascii_case("cod");

    let shipment = if let Some(existing) = existing_shipment {
        existing
    } else {
        let shipment_id = upsert_booking_intent(&prep_txn, order_id).await?;
        load_shipment_for_order(&prep_txn, order_id, true)
            .await?
            .ok_or_else(|| {
                TonicStatus::internal(format!(
                    "Booking intent inserted for order {} but shipment {} missing",
                    order_id, shipment_id
                ))
            })?
    };

    prep_txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Shipments
               SET logistics_status = 'booking_in_progress'
               WHERE shipment_id = ?"#,
            [shipment.shipment_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    prep_txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "UPDATE Orders SET updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
            [order_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let pickup_row = prep_txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT COALESCE(pickup_target_at, DATE_ADD(created_at, INTERVAL ? HOUR)) AS pickup_target_at
               FROM Orders
               WHERE OrderID = ?
               LIMIT 1"#,
            [
                crate::order_policy::pickup_delay_hours().into(),
                order_id.into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found(format!("Order {} not found", order_id)))?;
    let pickup_at: DateTime<Utc> = pickup_row
        .try_get("", "pickup_target_at")
        .map_err(|e| TonicStatus::internal(e.to_string()))?;

    prep_txn.commit().await.map_err(map_db_error_to_status)?;

    // Recompute COD payable (its own Shiprocket quote call) after prep_txn has already
    // committed and released its connection/lock — same reasoning as the booking call below.
    if is_cod {
        recompute_cod_payable_before_booking(db, order_id).await?;
    }

    let booking = match book_with_shiprocket(db, &shipment).await {
        Ok(booking) => booking,
        Err(error) => {
            warn!(
                order_id,
                error = %error,
                "Shiprocket booking call failed for queued booking intent"
            );
            crate::observability::record_shiprocket_booking_failure_total("provider_error");
            record_booking_failure(db, order_id, &error.to_string()).await?;
            return Ok(false);
        }
    };

    let (shipment_status, logistics_status, pickup_for_db, pickup_error) =
        match shiprocket::schedule_pickup_for_shipment(
            booking.shiprocket_shipment_id.as_str(),
            pickup_at,
            false,
        )
        .await
        {
            Ok(at) => ("pickup_scheduled", "booked", Some(at), None),
            Err(error) => {
                warn!(
                    order_id,
                    error = %error,
                    pickup_target_at = %pickup_at,
                    "pickup request failed after shipment booking; it will be retried"
                );
                (
                    "awb_assigned",
                    PICKUP_PENDING,
                    None,
                    Some(error.to_string()),
                )
            }
        };
    let can_customer_cancel = shipment_cancel_allowed_for_status(Some(logistics_status));

    let persist_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let persist_result: Result<(), TonicStatus> = async {
        let order_status = lock_order_status(&persist_txn, order_id).await?;
        let latest = load_shipment_for_order(&persist_txn, order_id, true).await?;
        let Some(latest_shipment) = latest else {
            return Ok(());
        };
        if shipment_is_fully_booked(&latest_shipment) {
            return Ok(());
        }

        persist_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET shiprocket_order_id = ?,
                       shiprocket_external_order_id = ?,
                       awb_code = ?,
                       carrier = ?,
                       shiprocket_status_id = ?,
                       shiprocket_status_label = ?,
                        shipment_status = ?,
                        pickup_scheduled_for = ?,
                        logistics_status = ?,
                        can_customer_cancel = ?
                    WHERE shipment_id = ?"#,
                [
                    booking.shiprocket_shipment_id.clone().into(),
                    booking
                        .shiprocket_order_id
                        .clone()
                        .unwrap_or_default()
                        .into(),
                    booking.awb_code.clone().into(),
                    booking.courier_name.clone().into(),
                    booking.shiprocket_status_id.unwrap_or(1).into(),
                    booking
                        .shiprocket_status_label
                        .clone()
                        .unwrap_or_else(|| "Booked".to_string())
                        .into(),
                    shipment_status.into(),
                    pickup_for_db.into(),
                    logistics_status.into(),
                    bool_to_i32(can_customer_cancel).into(),
                    latest_shipment.shipment_id.into(),
                ],
            ))
            .await
            .map_err(map_db_error_to_status)?;

        persist_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "UPDATE Orders SET fulfillment_status = 'booked', updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
                [order_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;

        if stop_booking_if_order_closed(&persist_txn, order_id, &order_status).await? {
            return Ok(());
        }

        if let Some(error) = pickup_error.as_deref() {
            record_pickup_failure(&persist_txn, order_id, &booking.awb_code, error).await?;
        }

        let booked_order = orders::Entity::find_by_id(order_id)
            .one(&persist_txn)
            .await
            .map_err(map_db_error_to_status)?;
        if let Some(order) = booked_order.as_ref() {
            let alert = AdminAlert::ShipmentBooked {
                courier: booking.courier_name.clone(),
                awb: booking.awb_code.clone(),
                shiprocket_order_id: booking
                    .shiprocket_order_id
                    .clone()
                    .filter(|id| !id.trim().is_empty()),
                pickup: pickup_for_db.map(format_pickup_ist),
            };
            enqueue_admin_alert(&persist_txn, order_id, order.user_id, &alert).await;
        }
        let public_order_ref_for_log = booked_order
            .map(|o| o.public_order_ref)
            .unwrap_or_default();
        crate::observability::log_operational_event(
            "shipment_booked",
            &[
                ("order_id", order_id.to_string()),
                ("public_order_ref", public_order_ref_for_log),
                (
                    "shiprocket_shipment_id",
                    booking.shiprocket_shipment_id.clone(),
                ),
                (
                    "shiprocket_order_id",
                    booking.shiprocket_order_id.clone().unwrap_or_default(),
                ),
                (
                    "courier",
                    if booking.courier_name.trim().is_empty() {
                        "unknown".to_string()
                    } else {
                        booking.courier_name.clone()
                    },
                ),
                ("awb_code", booking.awb_code.clone()),
                (
                    "pickup_scheduled_for",
                    pickup_for_db.map(|at| at.to_rfc3339()).unwrap_or_default(),
                ),
            ],
        );
        Ok(())
    }
    .await;

    match persist_result {
        Ok(()) => {
            persist_txn.commit().await.map_err(map_db_error_to_status)?;
            Ok(true)
        }
        Err(err) => {
            persist_txn.rollback().await.ok();
            let fallback_txn = db.begin().await.map_err(map_db_error_to_status)?;
            fallback_txn
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::MySql,
                    r#"UPDATE Shipments
                       SET shiprocket_order_id = ?,
                           shiprocket_external_order_id = ?,
                           awb_code = ?,
                           carrier = ?,
                           shiprocket_status_id = ?,
                           shiprocket_status_label = ?,
                           shipment_status = ?,
                           pickup_scheduled_for = ?,
                           logistics_status = 'booking_persist_pending',
                            can_customer_cancel = ?
                        WHERE order_id = ?"#,
                    [
                        booking.shiprocket_shipment_id.clone().into(),
                        booking
                            .shiprocket_order_id
                            .clone()
                            .unwrap_or_default()
                            .into(),
                        booking.awb_code.clone().into(),
                        booking.courier_name.clone().into(),
                        booking.shiprocket_status_id.unwrap_or(1).into(),
                        booking
                            .shiprocket_status_label
                            .clone()
                            .unwrap_or_else(|| "Booked".to_string())
                            .into(),
                        shipment_status.into(),
                        pickup_for_db.into(),
                        bool_to_i32(can_customer_cancel).into(),
                        order_id.into(),
                    ],
                ))
                .await
                .map_err(map_db_error_to_status)?;
            fallback_txn
                .commit()
                .await
                .map_err(map_db_error_to_status)?;
            Err(err)
        }
    }
}

async fn record_pickup_failure(
    txn: &DatabaseTransaction,
    order_id: i64,
    awb: &str,
    error: &str,
) -> Result<(), TonicStatus> {
    record_event(txn, order_id, PICKUP_FAILED, error).await?;
    if count_events(txn, order_id, PICKUP_FAILED).await? != ALERT_AFTER_FAILURES {
        return Ok(());
    }
    alert_shipment_problem(
        txn,
        order_id,
        "No courier pickup",
        awb,
        &format!(
            "We asked {ALERT_AFTER_FAILURES} times and Shiprocket did not book a pickup. The last \
             answer was: {error}. Request the pickup in Shiprocket. We keep trying, at most every \
             6 hours."
        ),
    )
    .await
}

/// Asks again for the pickups that Shiprocket refused, each at its own growing interval.
pub async fn retry_failed_pickups(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<(), TonicStatus> {
    let due = retry_is_due(PICKUP_FAILED);
    let rows = db
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            format!(
                r#"SELECT s.order_id,
                          COALESCE(o.pickup_target_at, DATE_ADD(o.created_at, INTERVAL ? HOUR))
                              AS pickup_target_at
                   FROM Shipments s
                   JOIN Orders o ON o.OrderID = s.order_id
                   WHERE s.logistics_status = ?
                     AND {due}
                   ORDER BY s.shipment_id ASC
                   LIMIT ?"#
            ),
            [
                crate::order_policy::pickup_delay_hours().into(),
                PICKUP_PENDING.into(),
                i64::try_from(batch_limit).unwrap_or(i64::MAX).into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    for row in rows {
        let order_id: i64 = row
            .try_get("", "order_id")
            .map_err(map_db_error_to_status)?;
        let pickup_at: DateTime<Utc> = row
            .try_get("", "pickup_target_at")
            .map_err(map_db_error_to_status)?;
        if let Err(error) = retry_pickup(db, order_id, pickup_at).await {
            warn!(order_id, error = %error, "pickup retry failed");
        }
    }
    Ok(())
}

async fn retry_pickup(
    db: &DatabaseConnection,
    order_id: i64,
    pickup_at: DateTime<Utc>,
) -> Result<(), TonicStatus> {
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    let order_status = lock_order_status(&txn, order_id).await?;
    let stopped = stop_booking_if_order_closed(&txn, order_id, &order_status).await?;
    let shipment = load_shipment_for_order(&txn, order_id, true).await?;
    txn.commit().await.map_err(map_db_error_to_status)?;
    let Some(shipment) = shipment.filter(|_| !stopped) else {
        return Ok(());
    };
    let shiprocket_shipment = shipment.shiprocket_order_id.as_deref().unwrap_or_default();
    let asked =
        shiprocket::schedule_pickup_for_shipment(shiprocket_shipment, pickup_at, true).await;

    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    match asked {
        Ok(at) => {
            // A cancellation or courier update that arrived meanwhile wins.
            txn.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET logistics_status = 'booked',
                       shipment_status = 'pickup_scheduled',
                       pickup_scheduled_for = ?
                   WHERE shipment_id = ?
                     AND logistics_status = ?"#,
                [
                    at.into(),
                    shipment.shipment_id.into(),
                    PICKUP_PENDING.into(),
                ],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        }
        Err(error) => {
            warn!(order_id, error = %error, "pickup request refused again");
            let awb = shipment.awb_code.as_deref().unwrap_or_default();
            record_pickup_failure(&txn, order_id, awb, &error.to_string()).await?;
        }
    }
    txn.commit().await.map_err(map_db_error_to_status)
}

/// Pickup time as the admin reads it, e.g. "03 Nov 2026, 10:00 AM IST".
fn format_pickup_ist(at: DateTime<Utc>) -> String {
    let ist = chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid IST offset");
    at.with_timezone(&ist)
        .format("%d %b %Y, %I:%M %p IST")
        .to_string()
}

pub async fn cancel_order_via_logistics(
    txn: &DatabaseTransaction,
    order_id: i64,
    acting_user_id: Option<i64>,
) -> Result<Option<proto::proto::core::OrderResponse>, TonicStatus> {
    let Some(shipment) = load_shipment_for_order(txn, order_id, true).await? else {
        return Ok(None);
    };
    let already_cancelled = shipment.logistics_status.as_deref() == Some("cancelled");
    if already_cancelled {
        return Ok(None);
    }

    if !shipment_has_provider_booking_reference(&shipment) {
        // No real logistics-partner booking behind this shipment row at all — e.g. one created
        // manually via the admin "create shipment" action without a Shiprocket order ID/AWB
        // (which also hardcodes `can_customer_cancel = 0` regardless). There's nothing to cancel
        // with a provider, so don't block on either check below; let the caller fall through to
        // ordinary local cancellation instead.
        return Ok(None);
    }

    // The courier may never finish such a parcel, so an admin can still ask for the cancellation.
    let admin_may_cancel = acting_user_id.is_none()
        && shipment
            .shiprocket_status_id
            .is_some_and(may_stay_unresolved);
    if !shipment.can_customer_cancel && !admin_may_cancel {
        return Err(TonicStatus::failed_precondition(
            "Order can no longer be cancelled because pickup/logistics is already in progress",
        ));
    }

    let cancel_ref = shipment
        .shiprocket_external_order_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or(shipment.shiprocket_order_id.as_deref())
        .ok_or_else(|| {
            TonicStatus::failed_precondition("Order has no Shiprocket identifier to cancel")
        })?;

    move_order_to_cancel_pending_logistics(txn, order_id).await?;
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE Shipments
           SET logistics_status = 'cancel_pending_logistics',
               can_customer_cancel = 1
           WHERE shipment_id = ?"#,
        [shipment.shipment_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;

    crate::observability::log_operational_event(
        "cancellation_initiated",
        &[
            ("order_id", order_id.to_string()),
            ("shiprocket_ref", cancel_ref.to_string()),
        ],
    );

    Err(TonicStatus::unavailable(
        "Shipment cancellation is pending with the logistics partner; retry will continue automatically",
    ))
}

/// Takes a plain `&DatabaseConnection`, not a `&DatabaseTransaction`: the COD branch below
/// calls `recompute_cod_payable_before_booking`, which makes its own outbound Shiprocket quote
/// call. Splitting validate/commit from that external call — instead of holding one
/// transaction open across all of it — means a caller processing many orders in sequence (see
/// `create_shipments_after_cancel_window_batch` below) never holds a pooled connection (or,
/// worse, a whole batch's worth of `FOR UPDATE` locks) open for the duration of N external
/// calls. The brief window between `prep_txn` committing and `write_txn` opening — during which
/// another actor could theoretically cancel this order — is the same class of race
/// `process_booking_intent` already accepts elsewhere in this file: `upsert_booking_intent`
/// only persists a "booking_pending" *intent*, not a real Shiprocket booking, and
/// `process_booking_intent` re-validates cancellation status (via `validate_order_can_be_booked`)
/// before it ever calls Shiprocket for the actual booking — so a stray intent row created here
/// on a since-cancelled order is caught and rejected there, never resulting in a real booking.
pub async fn book_order_after_validation(
    db: &DatabaseConnection,
    order_id: i64,
    now: DateTime<Utc>,
    event_name: &'static str,
) -> Result<i64, TonicStatus> {
    let prep_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let validation = validate_order_can_be_booked(&prep_txn, order_id, now, true).await?;
    let is_cod = validation.payment_method.eq_ignore_ascii_case("cod");
    prep_txn.commit().await.map_err(map_db_error_to_status)?;

    if is_cod {
        recompute_cod_payable_before_booking(db, order_id).await?;
    }

    let write_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let shipment_id = upsert_booking_intent(&write_txn, order_id).await?;
    write_txn.commit().await.map_err(map_db_error_to_status)?;

    crate::observability::log_operational_event(
        event_name,
        &[
            ("order_id", order_id.to_string()),
            ("shipment_id", shipment_id.to_string()),
            ("pickup_target_at", validation.pickup_target_at.to_rfc3339()),
            (
                "booking_opened_at",
                validation.earliest_booking_at.to_rfc3339(),
            ),
            ("order_status_name", validation.order_status_name),
        ],
    );
    info!(
        order_id, shipment_id,
        "validated shipment booking intent persisted; external booking deferred until post-commit worker"
    );

    Ok(shipment_id)
}

/// Selects only what `validate_order_can_be_booked` accepts. Anything else would be refused on every
/// run, and enough of those would fill each batch.
async fn claim_eligible_cancel_window_order_ids(
    txn: &DatabaseTransaction,
    batch_limit: u64,
) -> Result<Vec<i64>, TonicStatus> {
    let window_hours = crate::order_policy::cancel_window_hours();
    let eligibility_sql = format!(
        r#"SELECT o.OrderID
               FROM Orders o
               JOIN OrderStatus s ON s.StatusID = o.StatusID
                WHERE o.fulfillment_status = 'not_created'
                  AND s.StatusName NOT IN (
                      'cancelled', 'refunded', 'cancel_pending_logistics', 'needs_review'
                  )
                  AND NOT EXISTS (
                      SELECT 1
                      FROM Shipments sh
                      WHERE sh.order_id = o.OrderID
                        AND sh.logistics_status IN (
                            'booking_pending', 'booking_failed', 'booking_claimed',
                            'booking_in_progress', 'booking_persist_pending'
                        )
                  )
                  AND NOT EXISTS (
                      SELECT 1
                      FROM Shipments sh
                      WHERE sh.order_id = o.OrderID
                        AND sh.awb_code IS NOT NULL
                        AND sh.shiprocket_order_id IS NOT NULL
                  )
                  AND (
                      (o.payment_method = 'cod'
                       AND s.StatusName IN ('confirmed', 'processing', 'partially_cancelled'))
                      OR (COALESCE(o.payment_method, 'prepaid') <> 'cod'
                          AND o.payment_status = 'captured')
                  )
                 AND EXISTS (
                     SELECT 1
                     FROM OrderDetails od
                     WHERE od.OrderID = o.OrderID
                       AND od.item_status = 'active'
                  )
                  AND UTC_TIMESTAMP() >= COALESCE(
                      o.earliest_booking_at,
                      COALESCE(o.cancel_window_ends_at, DATE_ADD(o.created_at, INTERVAL {window_hours} HOUR))
                  )
                ORDER BY o.OrderID ASC
                LIMIT ?
                FOR UPDATE SKIP LOCKED"#
    );
    let rows = txn
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            eligibility_sql,
            [i64::try_from(batch_limit).unwrap_or(i64::MAX).into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let mut order_ids = Vec::with_capacity(rows.len());
    for row in rows {
        order_ids.push(row.try_get("", "OrderID").map_err(map_db_error_to_status)?);
    }
    Ok(order_ids)
}

/// Claims eligible orders in one short transaction (released immediately, see
/// `claim_eligible_cancel_window_order_ids`), then processes each one independently via
/// `book_order_after_validation`, which owns its own short transactions around its external
/// Shiprocket call. Previously this locked the whole batch `FOR UPDATE` and processed every
/// order (including any outbound Shiprocket quote calls) inside that one held transaction —
/// worst case, N sequential slow external calls all under one open connection and one held
/// batch-wide lock. No durable "claimed" marker beyond the row lock is needed here: unlike
/// `RefundAttempts`/`process_booking_intents_batch`'s claims, a redundant re-processing of an
/// already-`booking_pending` order by an overlapping worker tick is harmless —
/// `upsert_booking_intent` is idempotent (it just re-writes the same "pending" fields on the
/// existing row), and the real, non-idempotent action (the actual Shiprocket booking) is gated
/// separately and correctly by `process_booking_intents_batch`'s own durable status-based claim.
pub async fn create_shipments_after_cancel_window_batch(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<u64, TonicStatus> {
    let claim_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let order_ids = claim_eligible_cancel_window_order_ids(&claim_txn, batch_limit).await?;
    claim_txn.commit().await.map_err(map_db_error_to_status)?;

    let mut processed = 0_u64;
    for order_id in order_ids {
        match book_order_after_validation(
            db,
            order_id,
            Utc::now(),
            "shipment_booked_after_cancel_window",
        )
        .await
        {
            Ok(_) => processed += 1,
            Err(error) => {
                warn!(
                    order_id,
                    error = %error,
                    "delayed shipment booking failed; will retry on next worker tick"
                );
            }
        }
    }
    Ok(processed)
}

/// SQL: the last failure of this kind is long enough ago. Waits 5 minutes, doubling up to 6 hours.
fn retry_is_due(failure_event: &str) -> String {
    format!(
        r#"UTC_TIMESTAMP() >= COALESCE((
               SELECT DATE_ADD(
                   MAX(e.created_at),
                   INTERVAL LEAST(5 * POW(2, LEAST(COUNT(*), 8) - 1), 360) MINUTE
               )
               FROM OrderEvents e
               WHERE e.order_id = s.order_id
                 AND e.event_type = '{failure_event}'
           ), UTC_TIMESTAMP())"#
    )
}

pub async fn process_booking_intents_batch(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<u64, TonicStatus> {
    let reclaim_timeout_minutes = crate::order_policy::shipment_booking_reclaim_timeout_minutes();
    let stale_before = Utc::now() - Duration::minutes(reclaim_timeout_minutes);
    let due = retry_is_due(BOOKING_FAILED);
    let claim_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let rows = claim_txn
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            format!(
                r#"SELECT s.order_id,
                      s.logistics_status,
                      o.updated_at AS order_updated_at
               FROM Shipments s
               JOIN Orders o ON o.OrderID = s.order_id
               WHERE s.logistics_status IN (
                       'booking_pending',
                       'booking_claimed',
                       'booking_persist_pending'
                    )
                  OR (
                      s.logistics_status = 'booking_failed'
                      AND {due}
                  )
                  OR (
                      s.logistics_status = 'booking_in_progress'
                      AND o.updated_at < DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE)
                  )
               ORDER BY s.shipment_id ASC
               LIMIT ?
               FOR UPDATE SKIP LOCKED"#
            ),
            [
                reclaim_timeout_minutes.into(),
                i64::try_from(batch_limit).unwrap_or(i64::MAX).into(),
            ],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let mut order_ids = Vec::with_capacity(rows.len());
    let mut stale_in_progress_reclaimed = 0_u64;
    for row in rows {
        let order_id = row
            .try_get::<i64>("", "order_id")
            .map_err(map_db_error_to_status)?;
        let logistics_status = row
            .try_get::<Option<String>>("", "logistics_status")
            .map_err(map_db_error_to_status)?;
        let order_updated_at = row
            .try_get::<DateTime<Utc>>("", "order_updated_at")
            .map_err(map_db_error_to_status)?;
        let claimable =
            shipment_booking_claimable(logistics_status.as_deref(), order_updated_at, stale_before);
        if !claimable {
            continue;
        }
        if logistics_status.as_deref() == Some("booking_in_progress") {
            stale_in_progress_reclaimed += 1;
        }

        let claim = claim_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET logistics_status = 'booking_claimed'
                   WHERE order_id = ?
                     AND (
                         logistics_status IN (
                             'booking_pending',
                             'booking_failed',
                             'booking_claimed',
                             'booking_persist_pending'
                         )
                         OR (
                             logistics_status = 'booking_in_progress'
                             AND EXISTS (
                                 SELECT 1
                                 FROM Orders o
                                 WHERE o.OrderID = Shipments.order_id
                                   AND o.updated_at < DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE)
                             )
                         )
                     )"#,
                [order_id.into(), reclaim_timeout_minutes.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if claim.rows_affected() > 0 {
            order_ids.push(order_id);
        }
    }
    if stale_in_progress_reclaimed > 0 {
        warn!(
            stale_in_progress_reclaimed,
            reclaim_timeout_minutes, "shipment worker: reclaiming stale booking_in_progress rows"
        );
    }
    claim_txn.commit().await.map_err(map_db_error_to_status)?;

    let mut processed = 0_u64;
    for order_id in order_ids {
        match process_booking_intent(db, order_id).await {
            Ok(true) => processed += 1,
            Ok(false) => {}
            Err(error) => {
                warn!(order_id, error = %error, "queued shipment booking failed");
                if is_deadlock_status(&error) {
                    continue; // Nothing is wrong with the order; the next run tries again.
                }
                if let Err(e) = record_booking_failure(db, order_id, &error.to_string()).await {
                    warn!(order_id, error = %e, "could not record the booking failure");
                }
            }
        }
    }
    Ok(processed)
}

async fn claim_cancel_pending_logistics_order_ids(
    txn: &DatabaseTransaction,
    batch_limit: u64,
) -> Result<Vec<i64>, TonicStatus> {
    // Those that only wait for Shiprocket's answer come last and in any order, so that many of
    // them cannot keep others out of the batch.
    let due = retry_is_due(CANCEL_FAILED);
    let rows = txn
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            format!(
                r#"SELECT o.OrderID
               FROM Orders o
               JOIN Shipments s ON s.order_id = o.OrderID
               WHERE s.logistics_status IN ('cancel_requested', 'cancel_persist_pending')
                  OR (
                      s.logistics_status IN (
                          'cancel_pending_logistics',
                          'cancel_claimed',
                          'cancel_in_progress'
                      )
                      AND {due}
                  )
               ORDER BY s.logistics_status = 'cancel_requested', RAND()
               LIMIT ?
               FOR UPDATE SKIP LOCKED"#
            ),
            [i64::try_from(batch_limit).unwrap_or(i64::MAX).into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;

    let mut order_ids = Vec::with_capacity(rows.len());
    for row in rows {
        let order_id: i64 = row.try_get("", "OrderID").map_err(map_db_error_to_status)?;
        let claim = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET logistics_status = 'cancel_claimed'
                   WHERE order_id = ?
                     AND logistics_status IN (
                         'cancel_pending_logistics',
                         'cancel_claimed',
                         'cancel_in_progress',
                         'cancel_persist_pending'
                     )"#,
                [order_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        let waiting = load_shipment_for_order(txn, order_id, false)
            .await?
            .is_some_and(|s| s.logistics_status.as_deref() == Some(CANCEL_REQUESTED));
        if claim.rows_affected() > 0 || waiting {
            order_ids.push(order_id);
        }
    }
    Ok(order_ids)
}

/// Notes that the cancellation did not go through, which delays the next try, and tells an admin
/// once when it keeps failing.
async fn record_cancel_failure(
    txn: &DatabaseTransaction,
    shipment: &ShipmentLogisticsRecord,
    error: &str,
) -> Result<(), TonicStatus> {
    let order_id = shipment.order_id;
    record_event(txn, order_id, CANCEL_FAILED, error).await?;
    if count_events(txn, order_id, CANCEL_FAILED).await? != ALERT_AFTER_FAILURES
        || count_events(txn, order_id, CANCEL_BY_HAND).await? > 0
    {
        return Ok(());
    }
    alert_shipment_problem(
        txn,
        order_id,
        "Courier did not cancel",
        shipment.awb_code.as_deref().unwrap_or_default(),
        &format!(
            "We asked {ALERT_AFTER_FAILURES} times and Shiprocket did not cancel this parcel. The \
             last answer was: {error}. Cancel it in Shiprocket. Nothing is refunded until \
             Shiprocket confirms it. We keep trying, at most every 6 hours."
        ),
    )
    .await
}

/// The Shiprocket order that holds our parcel. `None` if it is not known for certain: cancelling
/// a guessed order could stop another customer's parcel.
async fn shiprocket_order_to_cancel(
    db: &DatabaseConnection,
    shipment: &ShipmentLogisticsRecord,
) -> Result<Option<String>, TonicStatus> {
    let non_empty = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    if let Some(id) = non_empty(&shipment.shiprocket_external_order_id) {
        return Ok(Some(id));
    }
    let awb = non_empty(&shipment.awb_code);
    let found = match non_empty(&shipment.shiprocket_order_id) {
        Some(id) => match shiprocket::find_order_of_shipment(&id, awb.as_deref()).await {
            Ok(found) => found,
            Err(error) => {
                warn!(order_id = shipment.order_id, error = %error, "could not look up the Shiprocket order to cancel");
                let txn = db.begin().await.map_err(map_db_error_to_status)?;
                record_cancel_failure(&txn, shipment, &error.to_string()).await?;
                txn.commit().await.map_err(map_db_error_to_status)?;
                return Ok(None);
            }
        },
        None => None,
    };
    let txn = db.begin().await.map_err(map_db_error_to_status)?;
    if let Some(id) = found.as_deref() {
        txn.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            "UPDATE Shipments SET shiprocket_external_order_id = ? WHERE shipment_id = ?",
            [id.into(), shipment.shipment_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    } else {
        if count_events(&txn, shipment.order_id, CANCEL_BY_HAND).await? == 0 {
            let advice =
                "We could not find this parcel's order in Shiprocket, so the cancellation \
                          was not sent. Cancel it in Shiprocket, then press \"Sync from \
                          Shiprocket\" on the order page. Nothing is refunded until then.";
            record_event(&txn, shipment.order_id, CANCEL_BY_HAND, advice).await?;
            alert_shipment_problem(
                &txn,
                shipment.order_id,
                "Cancel this parcel yourself",
                awb.as_deref().unwrap_or_default(),
                advice,
            )
            .await?;
        }
        record_cancel_failure(&txn, shipment, "the order was not found in Shiprocket").await?;
    }
    txn.commit().await.map_err(map_db_error_to_status)?;
    Ok(found)
}

pub async fn process_cancel_pending_logistics_order(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<bool, TonicStatus> {
    let prep_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let Some(shipment) = load_shipment_for_order(&prep_txn, order_id, true).await? else {
        prep_txn.rollback().await.ok();
        return Ok(false);
    };
    if shipment.logistics_status.as_deref() == Some("cancelled") {
        prep_txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(false);
    }
    let external_cancel_already_succeeded = shipment.logistics_status.as_deref()
        == Some("cancel_persist_pending")
        || shipment
            .shipment_status
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("cancelled"));

    let already_requested = shipment.logistics_status.as_deref() == Some(CANCEL_REQUESTED);
    prep_txn.commit().await.map_err(map_db_error_to_status)?;

    let cancel_ref = if external_cancel_already_succeeded {
        String::new()
    } else {
        match shiprocket_order_to_cancel(db, &shipment).await? {
            Some(id) => id,
            None => return Ok(false),
        }
    };
    if !external_cancel_already_succeeded && !already_requested {
        let prep_txn = db.begin().await.map_err(map_db_error_to_status)?;
        prep_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET logistics_status = 'cancel_in_progress',
                       can_customer_cancel = 0
                   WHERE shipment_id = ?"#,
                [shipment.shipment_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        prep_txn.commit().await.map_err(map_db_error_to_status)?;

        let mut refused = shiprocket::cancel_shiprocket_order(cancel_ref.as_str())
            .await
            .err();
        // We may have been stopped right after an earlier request, which cannot be repeated.
        if refused.is_some()
            && matches!(
                shiprocket::shiprocket_order_is_cancelled(cancel_ref.as_str()).await,
                Ok(true)
            )
        {
            refused = None;
        }
        if let Some(error) = refused {
            warn!(order_id, error = %error, "Shiprocket cancellation failed");
            crate::observability::record_shiprocket_cancel_failure_total("provider_error");
            let fail_txn = db.begin().await.map_err(map_db_error_to_status)?;
            let order_status = lock_order_status(&fail_txn, order_id).await?;
            // A courier update that arrived meanwhile wins.
            let waiting = fail_txn
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::MySql,
                    r#"UPDATE Shipments
                       SET logistics_status = 'cancel_pending_logistics',
                           can_customer_cancel = 1
                       WHERE shipment_id = ?
                         AND logistics_status = 'cancel_in_progress'"#,
                    [shipment.shipment_id.into()],
                ))
                .await
                .map_err(map_db_error_to_status)?;
            if waiting.rows_affected() > 0 {
                if !order_is_closed(&order_status) {
                    move_order_to_cancel_pending_logistics(&fail_txn, order_id).await?;
                }
                record_cancel_failure(&fail_txn, &shipment, &error.to_string()).await?;
            }
            fail_txn.commit().await.map_err(map_db_error_to_status)?;
            return Ok(false);
        }
        // From here on we only ask whether it is done. A courier update that arrived meanwhile wins.
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Shipments
               SET logistics_status = ?
               WHERE shipment_id = ?
                 AND logistics_status = 'cancel_in_progress'"#,
            [CANCEL_REQUESTED.into(), shipment.shipment_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    }

    if !external_cancel_already_succeeded {
        match shiprocket::shiprocket_order_is_cancelled(cancel_ref.as_str()).await {
            Ok(true) => {}
            Ok(false) => {
                info!(
                    order_id,
                    "Shiprocket has not confirmed the cancellation yet; nothing is refunded"
                );
                return Ok(false);
            }
            Err(error) => {
                warn!(order_id, error = %error, "could not check the cancellation at Shiprocket");
                return Ok(false);
            }
        }
    }

    let persist_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let persist_result: Result<(), TonicStatus> = async {
        let order_status = lock_order_status(&persist_txn, order_id).await?;
        // The same confirmation can also arrive as a courier update, which settles the order too.
        let latest = load_shipment_for_order(&persist_txn, order_id, true).await?;
        if latest.is_some_and(|s| {
            !s.logistics_status
                .as_deref()
                .is_some_and(|status| status.starts_with("cancel_"))
        }) {
            return Ok(());
        }
        persist_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Shipments
                   SET logistics_status = 'cancelled',
                       can_customer_cancel = 0,
                       shipment_status = 'cancelled',
                       shiprocket_status_label = COALESCE(shiprocket_status_label, 'Cancelled')
                   WHERE order_id = ?"#,
                [order_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;

        if order_is_closed(&order_status) {
            // Its refund and stock were settled when it was closed; only the parcel was left.
            return Ok(());
        }
        crate::handlers::coupons::release_coupon_use(&persist_txn, order_id).await?;
        if let Err(err) = ensure_local_order_cancelled(&persist_txn, order_id).await {
            if err.code() != tonic::Code::InvalidArgument {
                return Err(err);
            }
        }
        cancellation_saga::run_order_settlement(&persist_txn, order_id).await?;
        Ok(())
    }
    .await;

    match persist_result {
        Ok(()) => {
            persist_txn.commit().await.map_err(map_db_error_to_status)?;
            Ok(true)
        }
        Err(err) => {
            persist_txn.rollback().await.ok();
            let fallback_txn = db.begin().await.map_err(map_db_error_to_status)?;
            let order_status = lock_order_status(&fallback_txn, order_id).await?;
            fallback_txn
                .execute_raw(Statement::from_sql_and_values(
                    DbBackend::MySql,
                    r#"UPDATE Shipments
                       SET logistics_status = 'cancel_persist_pending',
                           shipment_status = 'cancelled',
                           can_customer_cancel = 0
                       WHERE order_id = ?"#,
                    [order_id.into()],
                ))
                .await
                .map_err(map_db_error_to_status)?;
            if !order_is_closed(&order_status) {
                move_order_to_cancel_pending_logistics(&fallback_txn, order_id).await?;
            }
            fallback_txn
                .commit()
                .await
                .map_err(map_db_error_to_status)?;
            Err(err)
        }
    }
}

pub async fn process_cancel_pending_logistics_orders(
    db: &DatabaseConnection,
    batch_limit: u64,
) -> Result<u64, TonicStatus> {
    let claim_txn = db.begin().await.map_err(map_db_error_to_status)?;
    let order_ids = claim_cancel_pending_logistics_order_ids(&claim_txn, batch_limit).await?;
    claim_txn.commit().await.map_err(map_db_error_to_status)?;

    let mut processed = 0_u64;
    for order_id in order_ids {
        match process_cancel_pending_logistics_order(db, order_id).await {
            Ok(true) => processed += 1,
            Ok(false) => {}
            Err(err) => warn!(order_id, error = %err, "cancel-pending-logistics retry failed"),
        }
    }
    Ok(processed)
}

pub async fn ensure_local_order_cancelled(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    order_state_machine::transition_order_status(
        txn,
        order_id,
        order_state_machine::OrderState::Cancelled,
        "status_changed",
        "system",
        Some("Order cancelled with its shipment"),
        None,
    )
    .await
}

/// Does nothing if the order is already waiting for the courier's cancellation.
async fn move_order_to_cancel_pending_logistics(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    let status_id = order_state_machine::get_status_id(txn, "cancel_pending_logistics")
        .await?
        .ok_or_else(|| TonicStatus::internal("OrderStatus 'cancel_pending_logistics' not found"))?;
    let moved = txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE Orders
               SET StatusID = ?,
                   updated_at = UTC_TIMESTAMP()
               WHERE OrderID = ?
                 AND StatusID <> ?"#,
            [status_id.into(), order_id.into(), status_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    if moved.rows_affected() == 0 {
        return Ok(());
    }
    create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id,
            event_type: "cancel_pending_logistics".to_string(),
            from_status: None,
            to_status: Some("cancel_pending_logistics".to_string()),
            actor_type: "system".to_string(),
            message: Some("Waiting for Shiprocket cancellation confirmation".to_string()),
        }),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{process_booking_intents_batch, shipment_booking_claimable};
    use chrono::{Duration, Utc};
    use core_db_entities::entity::shipments;
    use sea_orm::{DatabaseBackend, MockDatabase};

    #[test]
    fn stale_booking_in_progress_is_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        let updated_at = now - Duration::minutes(30);
        assert!(shipment_booking_claimable(
            Some("booking_in_progress"),
            updated_at,
            stale_before
        ));
    }

    #[test]
    fn fresh_booking_in_progress_is_not_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        let updated_at = now - Duration::minutes(2);
        assert!(!shipment_booking_claimable(
            Some("booking_in_progress"),
            updated_at,
            stale_before
        ));
    }

    #[test]
    fn booking_pending_is_always_claimable() {
        let now = Utc::now();
        let stale_before = now - Duration::minutes(12);
        assert!(shipment_booking_claimable(
            Some("booking_pending"),
            now,
            stale_before
        ));
    }

    #[tokio::test]
    async fn booking_claim_query_includes_stale_in_progress_reclaim_clause() {
        let db = MockDatabase::new(DatabaseBackend::MySql)
            .append_query_results(vec![Vec::<shipments::Model>::new()])
            .into_connection();
        let processed = process_booking_intents_batch(&db, 25)
            .await
            .expect("batch claim should succeed");
        assert_eq!(processed, 0);

        let logs = db.into_transaction_log();
        let sql: Vec<String> = logs
            .iter()
            .flat_map(|txn| {
                txn.statements()
                    .iter()
                    .map(|stmt| stmt.sql.to_ascii_lowercase())
            })
            .collect();
        let claim_select = sql
            .iter()
            .find(|stmt| stmt.contains("from shipments s"))
            .expect("shipment claim query present");
        assert!(claim_select.contains("booking_in_progress"));
        assert!(claim_select.contains("date_sub(utc_timestamp(), interval ? minute)"));
    }
}
