//! Category-scoped exchanges: same product, different size/colour, exact same price — a swap,
//! not a refund. Distinct pipeline from `handlers::returns` (which is refund-only).
//!
//! Fulfillment model: once an admin marks an exchange "received" (the original item physically
//! back in hand), the desired variant's stock is decremented, the original variant's stock is
//! restored, and a brand-new $0 replacement order is created via `place_order_admin` — so the
//! replacement gets its own full order/shipment/tracking lifecycle, exactly like a real order,
//! rather than silently mutating the original order in place.

use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::order_events::create_order_event;
use crate::handlers::outbox::enqueue_admin_alert;
use crate::handlers::returns::load_delivered_at;
use crate::integrations::shiprocket::{self, ShiprocketError};
use crate::integrations::shiprocket_status::{
    courier_status, shiprocket_status_label_for_id, CourierEffect,
};
use crate::notifications::admin_alert::AdminAlert;
use crate::order_policy;
use crate::procedures::orders::place_order_admin;
use chrono::Utc;
use core_db_entities::entity::{
    colors, exchange_requests, order_details, orders, product_categories, product_variants,
    products, sizes,
};
use proto::proto::core::{
    AdminMarkExchangeReceivedRequest, AdminUpdateExchangeStatusRequest, CreateOrderEventRequest,
    ExchangeRequestResponse, ExchangeRequestsResponse, PlaceOrderAdminLineItem,
    PlaceOrderAdminRequest, RequestExchangeRequest, ScheduleExchangePickupRequest,
    SearchExchangeRequestsRequest, SyncExchangePickupRequest,
};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait,
    DatabaseConnection, DatabaseTransaction, DbBackend, EntityTrait, IntoActiveModel,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Statement, TransactionTrait,
};
use tonic::{Request, Response, Status};

const STATUS_REQUESTED: &str = "requested";
const STATUS_APPROVED: &str = "approved";
const STATUS_IN_TRANSIT: &str = "in_transit";
const STATUS_RECEIVED: &str = "received";
const STATUS_COMPLETED: &str = "completed";
const STATUS_REJECTED: &str = "rejected";
const STATUS_CANCELLED: &str = "cancelled";

/// Saved as the pickup status while the courier is being asked. `pickup_scheduled_at` then holds
/// when that started, so a booking that was cut off can be tried again.
const PICKUP_BOOKING: &str = "Booking pickup";
const PICKUP_BOOKING_MINUTES: i64 = 10;

fn normalize_status(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

/// Forward only, and only while the item has not been received: from then on its stock is counted.
fn admin_may_move(current_status: &str, target_status: &str) -> bool {
    match target_status {
        STATUS_APPROVED => current_status == STATUS_REQUESTED,
        STATUS_IN_TRANSIT => matches!(current_status, STATUS_REQUESTED | STATUS_APPROVED),
        STATUS_REJECTED | STATUS_CANCELLED => matches!(
            current_status,
            STATUS_REQUESTED | STATUS_APPROVED | STATUS_IN_TRANSIT
        ),
        _ => false,
    }
}

fn status_allows_mark_received(current_status: &str) -> bool {
    matches!(
        current_status,
        STATUS_REQUESTED | STATUS_APPROVED | STATUS_IN_TRANSIT
    )
}

fn status_allows_admin_update_target(target_status: &str) -> bool {
    matches!(
        target_status,
        STATUS_REQUESTED | STATUS_APPROVED | STATUS_IN_TRANSIT | STATUS_REJECTED | STATUS_CANCELLED
    )
}

fn exchange_response(row: &exchange_requests::Model) -> ExchangeRequestResponse {
    ExchangeRequestResponse {
        exchange_id: row.exchange_id,
        order_id: row.order_id,
        user_id: row.user_id,
        order_detail_id: row.order_detail_id,
        desired_variant_id: row.desired_variant_id,
        quantity: row.quantity,
        status: row.status.clone(),
        reason: row.reason.clone(),
        created_at: row.created_at.to_rfc3339(),
        received_at: row.received_at.map(|v| v.to_rfc3339()),
        replacement_order_id: row.replacement_order_id,
        pickup_shiprocket_order_id: row.pickup_shiprocket_order_id.clone(),
        pickup_shiprocket_shipment_id: row.pickup_shiprocket_shipment_id.clone(),
        pickup_awb_code: row.pickup_awb_code.clone(),
        pickup_courier_name: row.pickup_courier_name.clone(),
        pickup_status: row.pickup_status.clone(),
        pickup_scheduled_at: row.pickup_scheduled_at.map(|v| v.to_rfc3339()),
        pickup_tracking_events_json: row.pickup_tracking_events.as_ref().map(|v| v.to_string()),
    }
}

fn map_shiprocket_error(error: ShiprocketError) -> Status {
    match error {
        ShiprocketError::NotConfigured => Status::failed_precondition(
            "Shiprocket is not configured (set SHIPROCKET_EMAIL/SHIPROCKET_PASSWORD)",
        ),
        other => Status::unavailable(format!("Shiprocket request failed: {other}")),
    }
}

/// Effective selling price of a variant: the product's base price plus that variant's own
/// delta (e.g. a larger size costing more) — the same arithmetic checkout itself uses.
fn variant_price_minor(product: &products::Model, variant: &product_variants::Model) -> i64 {
    i64::from(product.price_paise) + i64::from(variant.additional_price.unwrap_or(0))
}

pub async fn request_exchange(
    txn: &DatabaseTransaction,
    request: Request<RequestExchangeRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(Status::invalid_argument("Exchange reason is required"));
    }

    let order = orders::Entity::find_by_id(req.order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order not found"))?;
    if order.user_id != req.user_id {
        return Err(Status::not_found("Order not found"));
    }

    let detail = order_details::Entity::find_by_id(req.order_detail_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order item not found"))?;
    if detail.order_id != req.order_id {
        return Err(Status::not_found("Order item not found"));
    }
    if detail.item_status.eq_ignore_ascii_case("cancelled")
        || detail.item_status.eq_ignore_ascii_case("exchanged")
    {
        return Err(Status::failed_precondition(
            "This item has already been cancelled or exchanged",
        ));
    }

    let delivered_at = load_delivered_at(txn, &order).await?;
    let delivered_at = delivered_at.ok_or_else(|| {
        Status::failed_precondition("Exchanges can be requested only after delivery")
    })?;
    if !order_policy::is_within_return_window(delivered_at, Utc::now()) {
        return Err(Status::failed_precondition("Exchange window has closed"));
    }

    let variant = product_variants::Entity::find_by_id(detail.variant_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("Order item's variant no longer exists"))?;
    let product = products::Entity::find_by_id(variant.product_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("Order item's product no longer exists"))?;
    let category = product_categories::Entity::find_by_id(product.category_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("Product's category no longer exists"))?;
    if category.exchange_eligible == 0 {
        return Err(Status::failed_precondition(
            "This product's category is not eligible for exchanges",
        ));
    }

    let desired_variant = product_variants::Entity::find_by_id(req.desired_variant_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Desired variant not found"))?;
    if desired_variant.product_id != product.product_id {
        return Err(Status::invalid_argument(
            "Exchanges are only allowed for a different size/colour of the same product",
        ));
    }
    if desired_variant.variant_id == variant.variant_id {
        return Err(Status::invalid_argument(
            "Desired variant must be different from the one originally purchased",
        ));
    }
    if variant_price_minor(&product, &variant) != variant_price_minor(&product, &desired_variant) {
        return Err(Status::failed_precondition(
            "Exchanges are only available when the replacement is the exact same price — request a return instead",
        ));
    }

    let quantity = req.quantity.unwrap_or(detail.quantity);
    if quantity <= 0 || quantity > detail.quantity {
        return Err(Status::invalid_argument(
            "Exchange quantity must be positive and not exceed the purchased quantity",
        ));
    }

    let open_exchange_count = exchange_requests::Entity::find()
        .filter(exchange_requests::Column::OrderDetailId.eq(req.order_detail_id))
        .filter(exchange_requests::Column::Status.is_not_in([STATUS_REJECTED, STATUS_CANCELLED]))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)?;
    if open_exchange_count > 0 {
        return Err(Status::failed_precondition(
            "This item already has an active exchange request",
        ));
    }

    let open_return_count = txn
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"SELECT COUNT(*) AS cnt
               FROM ReturnRequestItems rri
               JOIN ReturnRequests rr ON rr.return_id = rri.return_id
               WHERE rri.order_detail_id = ?
                 AND rr.status NOT IN ('rejected', 'cancelled')"#,
            [req.order_detail_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?
        .and_then(|row| row.try_get::<i64>("", "cnt").ok())
        .unwrap_or(0);
    if open_return_count > 0 {
        return Err(Status::failed_precondition(
            "This item already has an active return request",
        ));
    }

    let inserted = exchange_requests::ActiveModel {
        exchange_id: ActiveValue::NotSet,
        order_id: ActiveValue::Set(req.order_id),
        user_id: ActiveValue::Set(req.user_id),
        order_detail_id: ActiveValue::Set(req.order_detail_id),
        desired_variant_id: ActiveValue::Set(req.desired_variant_id),
        quantity: ActiveValue::Set(quantity),
        status: ActiveValue::Set(STATUS_REQUESTED.to_string()),
        reason: ActiveValue::Set(reason.to_string()),
        replacement_order_id: ActiveValue::Set(None),
        created_at: ActiveValue::NotSet,
        received_at: ActiveValue::Set(None),
        pickup_shiprocket_order_id: ActiveValue::Set(None),
        pickup_shiprocket_shipment_id: ActiveValue::Set(None),
        pickup_awb_code: ActiveValue::Set(None),
        pickup_courier_name: ActiveValue::Set(None),
        pickup_status: ActiveValue::Set(None),
        pickup_scheduled_at: ActiveValue::Set(None),
        pickup_tracking_events: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .map_err(map_db_error_to_status)?;

    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id: req.order_id,
            event_type: "exchange_requested".to_string(),
            from_status: None,
            to_status: Some(STATUS_REQUESTED.to_string()),
            actor_type: "customer".to_string(),
            message: Some(format!(
                "Exchange requested for order item {}: {}",
                req.order_detail_id, reason
            )),
        }),
    )
    .await;

    let item_title = detail
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(product.name.as_str());
    let alert = AdminAlert::ExchangeRequested {
        item: format!("{item_title} x{quantity}"),
        from: variant_label(txn, &variant).await?,
        to: variant_label(txn, &desired_variant).await?,
        reason: reason.to_string(),
    };
    enqueue_admin_alert(txn, req.order_id, req.user_id, &alert).await;

    Ok(Response::new(ExchangeRequestsResponse {
        items: vec![exchange_response(&inserted)],
    }))
}

/// Human label for a variant in admin alerts: "M / Red", "M", or "variant 12" as a fallback.
async fn variant_label(
    txn: &DatabaseTransaction,
    variant: &product_variants::Model,
) -> Result<String, Status> {
    let mut parts = Vec::new();
    if let Some(size_id) = variant.size_id {
        if let Some(size) = sizes::Entity::find_by_id(size_id)
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
        {
            parts.push(size.size_name);
        }
    }
    if let Some(color_id) = variant.color_id {
        if let Some(color) = colors::Entity::find_by_id(color_id)
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
        {
            parts.push(color.color_name);
        }
    }
    if parts.is_empty() {
        return Ok(format!("variant {}", variant.variant_id));
    }
    Ok(parts.join(" / "))
}

pub async fn search_exchange_requests(
    txn: &DatabaseTransaction,
    request: Request<SearchExchangeRequestsRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();
    let rows = exchange_requests::Entity::find()
        .apply_if(req.exchange_id, |query, v| {
            query.filter(exchange_requests::Column::ExchangeId.eq(v))
        })
        .apply_if(req.order_id, |query, v| {
            query.filter(exchange_requests::Column::OrderId.eq(v))
        })
        .apply_if(req.user_id, |query, v| {
            query.filter(exchange_requests::Column::UserId.eq(v))
        })
        .order_by_desc(exchange_requests::Column::ExchangeId)
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;

    Ok(Response::new(ExchangeRequestsResponse {
        items: rows.iter().map(exchange_response).collect(),
    }))
}

pub async fn admin_update_exchange_status(
    txn: &DatabaseTransaction,
    request: Request<AdminUpdateExchangeStatusRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();
    let target_status = normalize_status(&req.status);
    if !status_allows_admin_update_target(&target_status) {
        return Err(Status::invalid_argument(
            "Unsupported exchange status transition target",
        ));
    }

    let row = exchange_requests::Entity::find_by_id(req.exchange_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    let current_status = normalize_status(&row.status);

    if current_status == target_status {
        return Ok(Response::new(ExchangeRequestsResponse {
            items: vec![exchange_response(&row)],
        }));
    }

    if row.received_at.is_some() || !admin_may_move(&current_status, &target_status) {
        return Err(Status::failed_precondition(format!(
            "An exchange cannot go from {current_status} to {target_status}"
        )));
    }

    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE ExchangeRequests SET status = ? WHERE exchange_id = ?",
        [target_status.clone().into(), row.exchange_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;

    let note = req.note.unwrap_or_default();
    let note = note.trim();
    let _ = create_order_event(
        txn,
        Request::new(CreateOrderEventRequest {
            order_id: row.order_id,
            event_type: format!("exchange_{}", target_status),
            from_status: Some(current_status),
            to_status: Some(target_status.clone()),
            actor_type: "admin".to_string(),
            message: if note.is_empty() {
                Some(format!(
                    "Exchange {} updated to {}",
                    row.exchange_id, target_status
                ))
            } else {
                Some(format!(
                    "Exchange {} updated to {}: {}",
                    row.exchange_id, target_status, note
                ))
            },
        }),
    )
    .await;

    let updated = exchange_requests::Entity::find_by_id(row.exchange_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    Ok(Response::new(ExchangeRequestsResponse {
        items: vec![exchange_response(&updated)],
    }))
}

/// Admin marks the original item received back at the store. This is the one step that actually
/// does something physical: restores the original variant's stock, decrements the desired
/// variant's stock, and creates a brand-new $0 replacement order (its own shipment/tracking
/// lifecycle, via the same `place_order_admin` path manual admin sales use).
///
/// Deliberately idempotent/retryable: if the replacement order fails to create (e.g. the desired
/// variant sold out in the meantime), the exchange is left in `received` with the original item's
/// stock already restored but no `replacement_order_id` — calling this again retries just the
/// replacement-order step rather than re-restoring stock or erroring on "wrong state".
pub async fn admin_mark_exchange_received(
    db: &DatabaseConnection,
    request: Request<AdminMarkExchangeReceivedRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();

    let prep_txn = db.begin().await.map_err(|e| {
        Status::internal(format!(
            "failed to begin admin_mark_exchange_received txn: {e}"
        ))
    })?;

    let row = exchange_requests::Entity::find_by_id(req.exchange_id)
        .lock(LockType::Update)
        .one(&prep_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    let current_status = normalize_status(&row.status);

    if row.replacement_order_id.is_some() {
        // Already fully completed — return as-is, same "already done, no-op" shape as the
        // returns equivalent.
        prep_txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(Response::new(ExchangeRequestsResponse {
            items: vec![exchange_response(&row)],
        }));
    }

    let already_received = current_status == STATUS_RECEIVED || row.received_at.is_some();
    if !status_allows_mark_received(&current_status) && !already_received {
        return Err(Status::failed_precondition(
            "Exchange request cannot be marked received in its current state",
        ));
    }

    let order = orders::Entity::find_by_id(row.order_id)
        .one(&prep_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Original order not found"))?;

    let detail = order_details::Entity::find_by_id(row.order_detail_id)
        .one(&prep_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Original order item not found"))?;

    if !already_received {
        // Restore the original variant's stock — the physical item is back in the store.
        let restore = prep_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE Inventory SET QuantityAvailable = QuantityAvailable + ? WHERE VariantID = ?"#,
                [row.quantity.into(), detail.variant_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if restore.rows_affected() == 0 {
            return Err(Status::failed_precondition(format!(
                "No inventory row exists for variant {} while restoring the exchanged item",
                detail.variant_id
            )));
        }

        prep_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE OrderDetails SET item_status = 'exchanged' WHERE OrderDetailID = ?"#,
                [detail.order_detail_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;

        prep_txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE ExchangeRequests
                   SET status = 'received',
                       received_at = COALESCE(received_at, UTC_TIMESTAMP())
                   WHERE exchange_id = ?"#,
                [row.exchange_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;

        let _ = create_order_event(
            &prep_txn,
            Request::new(CreateOrderEventRequest {
                order_id: row.order_id,
                event_type: "exchange_received".to_string(),
                from_status: Some(current_status),
                to_status: Some(STATUS_RECEIVED.to_string()),
                actor_type: "admin".to_string(),
                message: Some(format!(
                    "Exchange {} item received at store; original stock restored",
                    row.exchange_id
                )),
            }),
        )
        .await;
    }

    prep_txn.commit().await.map_err(map_db_error_to_status)?;

    // The replacement order and its link to the exchange are saved together, with the exchange
    // locked: a second click or a retry waits here, then finds the order that was already made.
    let finish_txn = db
        .begin()
        .await
        .map_err(|e| Status::internal(format!("failed to begin exchange-completion txn: {e}")))?;
    let current = exchange_requests::Entity::find_by_id(row.exchange_id)
        .lock(LockType::Update)
        .one(&finish_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    if current.replacement_order_id.is_some() {
        finish_txn.commit().await.map_err(map_db_error_to_status)?;
        return Ok(Response::new(ExchangeRequestsResponse {
            items: vec![exchange_response(&current)],
        }));
    }

    // Line item is recorded at the real per-unit price (for accurate order/shipment
    // records) but the order total is $0 — this replacement was already paid for as part of the
    // original order, so it must never look like a second real sale in revenue reporting.
    let replacement = place_order_admin::place_order_admin_in(
        &finish_txn,
        PlaceOrderAdminRequest {
            user_id: row.user_id,
            shipping_address_id: order.shipping_address_id,
            // Nothing is left to pay. As a cash order it would gain a delivery charge at booking.
            payment_method: "prepaid".to_string(),
            line_items: vec![PlaceOrderAdminLineItem {
                variant_id: row.desired_variant_id,
                quantity: row.quantity,
                price_paise: 0,
            }],
            shipping_minor: Some(0),
            applied_coupon_id: None,
            applied_coupon_code: None,
            applied_discount_paise: None,
            allow_over_limit: true,
        },
    )
    .await?
    .into_inner()
    .items
    .into_iter()
    .next()
    .ok_or_else(|| Status::internal("place_order_admin returned no order"))?;

    finish_txn
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::MySql,
            r#"UPDATE ExchangeRequests SET status = 'completed', replacement_order_id = ? WHERE exchange_id = ?"#,
            [replacement.order_id.into(), row.exchange_id.into()],
        ))
        .await
        .map_err(map_db_error_to_status)?;
    let _ = create_order_event(
        &finish_txn,
        Request::new(CreateOrderEventRequest {
            order_id: row.order_id,
            event_type: "exchange_completed".to_string(),
            from_status: Some(STATUS_RECEIVED.to_string()),
            to_status: Some(STATUS_COMPLETED.to_string()),
            actor_type: "admin".to_string(),
            message: Some(format!(
                "Exchange {} completed — replacement order {} created",
                row.exchange_id, replacement.order_id
            )),
        }),
    )
    .await;
    finish_txn.commit().await.map_err(map_db_error_to_status)?;

    let updated = exchange_requests::Entity::find_by_id(row.exchange_id)
        .one(db)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    Ok(Response::new(ExchangeRequestsResponse {
        items: vec![exchange_response(&updated)],
    }))
}

/// Books the reverse-pickup leg via Shiprocket (courier collects the original item from the
/// customer, delivers it to the warehouse). Deliberately its own explicit action, distinct from
/// `admin_update_exchange_status`, so approving an exchange never itself fires a real courier
/// request — an admin has to take this second, separate action.
pub async fn schedule_exchange_pickup(
    db: &DatabaseConnection,
    request: Request<ScheduleExchangePickupRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();

    let precheck_txn = db.begin().await.map_err(|e| {
        Status::internal(format!("failed to begin schedule_exchange_pickup txn: {e}"))
    })?;
    let row = exchange_requests::Entity::find_by_id(req.exchange_id)
        .lock(LockType::Update)
        .one(&precheck_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;

    if row.pickup_awb_code.is_some() {
        // Already booked — idempotent no-op, same shape as admin_mark_exchange_received's
        // "already done" early return.
        precheck_txn
            .commit()
            .await
            .map_err(map_db_error_to_status)?;
        return Ok(Response::new(ExchangeRequestsResponse {
            items: vec![exchange_response(&row)],
        }));
    }
    let current_status = normalize_status(&row.status);
    if !matches!(current_status.as_str(), STATUS_APPROVED | STATUS_IN_TRANSIT) {
        return Err(Status::failed_precondition(
            "Pickup can only be scheduled once the exchange has been approved",
        ));
    }
    let being_booked = row.pickup_status.as_deref() == Some(PICKUP_BOOKING)
        && row.pickup_scheduled_at.is_some_and(|started| {
            started > Utc::now() - chrono::Duration::minutes(PICKUP_BOOKING_MINUTES)
        });
    if being_booked {
        return Err(Status::failed_precondition(
            "A pickup is already being booked for this exchange. Refresh the page in a minute",
        ));
    }
    let mut claim = row.into_active_model();
    claim.pickup_status = ActiveValue::Set(Some(PICKUP_BOOKING.to_string()));
    claim.pickup_scheduled_at = ActiveValue::Set(Some(Utc::now()));
    claim
        .update(&precheck_txn)
        .await
        .map_err(map_db_error_to_status)?;
    precheck_txn
        .commit()
        .await
        .map_err(map_db_error_to_status)?;

    // Real network call, deliberately outside any open transaction — mirrors how place_order.rs
    // never holds a DB transaction across an outbound Razorpay/Shiprocket call.
    let booking = match shiprocket::create_reverse_pickup_for_exchange(db, req.exchange_id).await {
        Ok(booking) => booking,
        Err(error) => {
            // Give the claim back, so the admin can try again straight away.
            db.execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                "UPDATE ExchangeRequests SET pickup_status = NULL, pickup_scheduled_at = NULL \
                 WHERE exchange_id = ? AND pickup_awb_code IS NULL AND pickup_status = ?",
                [req.exchange_id.into(), PICKUP_BOOKING.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
            return Err(map_shiprocket_error(error));
        }
    };

    let finish_txn = db.begin().await.map_err(|e| {
        Status::internal(format!("failed to begin exchange-pickup-booked txn: {e}"))
    })?;
    let row = exchange_requests::Entity::find_by_id(req.exchange_id)
        .one(&finish_txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    let mut active = row.into_active_model();
    active.pickup_shiprocket_order_id = ActiveValue::Set(booking.shiprocket_order_id.clone());
    active.pickup_shiprocket_shipment_id =
        ActiveValue::Set(Some(booking.shiprocket_shipment_id.clone()));
    active.pickup_awb_code = ActiveValue::Set(Some(booking.awb_code.clone()));
    active.pickup_courier_name = ActiveValue::Set(Some(booking.courier_name.clone()));
    active.pickup_status = ActiveValue::Set(booking.shiprocket_status_label.clone());
    active.pickup_scheduled_at = ActiveValue::Set(Some(Utc::now()));
    let updated = active
        .update(&finish_txn)
        .await
        .map_err(map_db_error_to_status)?;

    let _ = create_order_event(
        &finish_txn,
        Request::new(CreateOrderEventRequest {
            order_id: updated.order_id,
            event_type: "exchange_pickup_scheduled".to_string(),
            from_status: None,
            to_status: None,
            actor_type: "admin".to_string(),
            message: Some(format!(
                "Reverse-pickup booked for exchange {}: AWB {} via {}",
                req.exchange_id, booking.awb_code, booking.courier_name
            )),
        }),
    )
    .await;
    finish_txn.commit().await.map_err(map_db_error_to_status)?;

    Ok(Response::new(ExchangeRequestsResponse {
        items: vec![exchange_response(&updated)],
    }))
}

/// Refreshes the reverse-pickup shipment's tracking from Shiprocket. Once the courier reports it
/// delivered to the warehouse (the same "delivered" statuses as for forward shipments;
/// a partial delivery is left to the admin), automatically proceeds exactly as if admin had clicked
/// "Mark received" — restoring stock and creating the replacement order — per the decision that
/// courier confirmation is trusted without a separate manual click.
pub async fn sync_exchange_pickup(
    db: &DatabaseConnection,
    request: Request<SyncExchangePickupRequest>,
) -> Result<Response<ExchangeRequestsResponse>, Status> {
    let req = request.into_inner();

    let row = exchange_requests::Entity::find_by_id(req.exchange_id)
        .one(db)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;

    let Some(awb) = row.pickup_awb_code.clone() else {
        return Err(Status::failed_precondition(
            "No pickup has been scheduled for this exchange yet",
        ));
    };

    // Already past the point where tracking matters — nothing to sync.
    if row.replacement_order_id.is_some() {
        return Ok(Response::new(ExchangeRequestsResponse {
            items: vec![exchange_response(&row)],
        }));
    }

    let snapshot = shiprocket::track_shipment_by_awb(&awb)
        .await
        .map_err(map_shiprocket_error)?;

    let txn = db
        .begin()
        .await
        .map_err(|e| Status::internal(format!("failed to begin sync_exchange_pickup txn: {e}")))?;
    let current_status = normalize_status(&row.status);
    let label = snapshot
        .status_label
        .clone()
        .or_else(|| snapshot.status_id.map(shiprocket_status_label_for_id));
    let mut active = row.clone().into_active_model();
    if label.is_some() {
        active.pickup_status = ActiveValue::Set(label);
    }
    if let Some(events) = snapshot.scan_events.clone() {
        if events.is_array() {
            active.pickup_tracking_events = ActiveValue::Set(Some(events));
        }
    }
    active.update(&txn).await.map_err(map_db_error_to_status)?;
    txn.commit().await.map_err(map_db_error_to_status)?;

    let delivered_to_warehouse = snapshot
        .status_id
        .and_then(courier_status)
        .is_some_and(|status| status.effect == CourierEffect::Delivered);
    if delivered_to_warehouse && status_allows_mark_received(&current_status) {
        return admin_mark_exchange_received(
            db,
            Request::new(AdminMarkExchangeReceivedRequest {
                exchange_id: req.exchange_id,
            }),
        )
        .await;
    }

    let updated = exchange_requests::Entity::find_by_id(req.exchange_id)
        .one(db)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Exchange request not found"))?;
    Ok(Response::new(ExchangeRequestsResponse {
        items: vec![exchange_response(&updated)],
    }))
}
