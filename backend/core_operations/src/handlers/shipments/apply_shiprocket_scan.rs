//! Applies what the courier reports about a parcel to the shipment and its order.
//!
//! Webhooks and tracking lookups both come through [`record_courier_update`]. Shiprocket sends
//! updates more than once and out of order, so every step is safe to repeat, and an older update
//! cannot undo a newer one.

use crate::cancellation_saga;
use crate::handlers::coupons::release_coupon_use;
use crate::handlers::db_errors::{is_deadlock_status, map_db_error_to_status};
use crate::handlers::outbox::enqueue::{enqueue_admin_alert_required, ADMIN_ORDER_EMAIL};
use crate::handlers::shipments::logistics_workflow::{
    alert_shipment_problem, count_events, ensure_local_order_cancelled, lock_order_status,
    order_is_closed, record_event, shipment_cancel_allowed_for_status, COURIER_WAITING,
    PICKUP_PENDING,
};
use crate::integrations::shiprocket_status::{
    courier_status, may_stay_unresolved, parse_shiprocket_status_id,
    shiprocket_status_label_for_id, CourierEffect, CourierStage, CourierStatus,
};
use crate::notifications::admin_alert::AdminAlert;
use crate::order_state_machine::{self, OrderState};
use chrono::{DateTime, NaiveDateTime, Utc};
use core_db_entities::entity::sea_orm_active_enums::ShipmentStatus;
use core_db_entities::entity::{orders, shipments};
use sea_orm::{
    sea_query::LockType, ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait,
    DatabaseTransaction, DbBackend, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder,
    QuerySelect, Statement,
};
use serde_json::{json, Value as JsonVal};
use tonic::Status as TonicStatus;
use tracing::{info, warn};

/// `Shipments.shiprocket_status_label` is VARCHAR(128).
const MAX_LABEL_CHARS: usize = 128;
/// The tracking number in the message Shiprocket sends when the webhook is set up.
const SETUP_TEST_AWB: &str = "123456";

#[derive(Debug, Clone, Default)]
pub struct CourierUpdate {
    /// `shipment_status_id`, never the order's `current_status_id`.
    pub status_id: Option<i32>,
    pub label: Option<String>,
    /// Scan history, when the courier sent one.
    pub scans: Option<JsonVal>,
    /// When it happened, in Indian time.
    pub at: Option<NaiveDateTime>,
}

impl CourierUpdate {
    pub fn from_webhook_item(item: &JsonVal) -> Self {
        let (status_id, label, scans) = extract_scan_from_webhook_item(item);
        let at = json_text(item, "date")
            .and_then(|s| parse_shiprocket_time(&s))
            .or_else(|| latest_scan_time(scans.as_ref()))
            .or_else(|| {
                json_text(item, "current_timestamp").and_then(|s| parse_shiprocket_time(&s))
            });
        Self {
            status_id,
            label,
            scans,
            at,
        }
    }
}

/// Records the update on the shipment and, for the few statuses that matter, on the order.
pub async fn record_courier_update(
    txn: &DatabaseTransaction,
    shipment_id: i64,
    update: CourierUpdate,
) -> Result<shipments::Model, TonicStatus> {
    let order_id = shipments::Entity::find_by_id(shipment_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Shipment not found"))?
        .order_id;
    // The order first, then the shipment: cancelling and booking lock them in the same order.
    lock_order_status(txn, order_id).await?;
    // Copies of one update can arrive together; the lock makes the second see the first.
    let shipment = shipments::Entity::find_by_id(shipment_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Shipment not found"))?;
    let finished = matches!(
        shipment.shipment_status,
        ShipmentStatus::Delivered | ShipmentStatus::Cancelled | ShipmentStatus::RtoDelivered
    );

    let Some(id) = update.status_id else {
        if finished || is_older(&shipment, &update) {
            return Ok(shipment);
        }
        let mut active = shipment.into_active_model();
        if !set_scans(&mut active, None, &update) {
            return active.try_into().map_err(map_db_error_to_status);
        }
        return active.update(txn).await.map_err(map_db_error_to_status);
    };
    let Some(status) = courier_status(id) else {
        warn!(
            order_id,
            shipment_id,
            shiprocket_status_id = id,
            label = ?update.label,
            "unknown Shiprocket status number; the order and shipment state are unchanged"
        );
        if finished || is_older(&shipment, &update) {
            return Ok(shipment);
        }
        // Keep the number and wording for a person to read, next to the last known state.
        let mut active = shipment.into_active_model();
        set_reported_status(&mut active, id, &update);
        return active.update(txn).await.map_err(map_db_error_to_status);
    };

    let repeated = shipment.shiprocket_status_id == Some(id);
    if finished {
        if shipment.shipment_status == status.shipment {
            let updated = if repeated {
                shipment
            } else {
                let mut active = shipment.into_active_model();
                set_reported_status(&mut active, id, &update);
                active.update(txn).await.map_err(map_db_error_to_status)?
            };
            apply_to_order(txn, &updated, id, &status, repeated).await?;
            return Ok(updated);
        }
        info!(
            order_id,
            shipment_id,
            shiprocket_status_id = id,
            shipment_status = ?shipment.shipment_status,
            "courier update ignored: the parcel is already finished"
        );
        if matches!(
            status.effect,
            CourierEffect::Delivered | CourierEffect::ReturnedToUs | CourierEffect::Cancelled
        ) {
            let advice = format!(
                "We already have this parcel as {}. Nothing was changed or refunded. \
                 Check it in Shiprocket.",
                finished_as(&shipment.shipment_status)
            );
            alert_admin(txn, &shipment, &status, &advice, true).await?;
        } else if shipment.shipment_status == ShipmentStatus::Cancelled
            && status.stage == CourierStage::WithCourier
            && !is_older(&shipment, &update)
        {
            tell_admin_if_order_is_closed(txn, &shipment).await?;
        }
        return Ok(shipment);
    }

    let decides_the_end = matches!(
        status.effect,
        CourierEffect::Delivered | CourierEffect::ReturnedToUs | CourierEffect::Cancelled
    );
    if !decides_the_end && (is_older(&shipment, &update) || goes_back(&shipment, &status, &update))
    {
        info!(
            order_id,
            shipment_id,
            shiprocket_status_id = id,
            current_status_id = ?shipment.shiprocket_status_id,
            "courier update ignored: a newer one was already recorded"
        );
        return Ok(shipment);
    }

    // A booking or cancellation in progress still owns these fields.
    let workflow_busy = shipment
        .logistics_status
        .as_deref()
        .is_some_and(|s| s.starts_with("cancel_") || s.starts_with("booking_"));
    // We still have to ask for the pickup until the courier says that one is arranged.
    let pickup_missing = shipment.logistics_status.as_deref() == Some(PICKUP_PENDING)
        && status.logistics == "ready_to_ship";
    let keep_workflow = (workflow_busy && !decides_the_end) || pickup_missing;

    let mut active = shipment.into_active_model();
    set_reported_status(&mut active, id, &update);
    active.shipment_status = ActiveValue::Set(status.shipment.clone());
    if status.effect == CourierEffect::Delivered {
        active.delivered_at = ActiveValue::Set(Some(to_utc(update.at)));
    }
    if !keep_workflow {
        let can_cancel = shipment_cancel_allowed_for_status(Some(status.logistics));
        active.logistics_status = ActiveValue::Set(Some(status.logistics.to_string()));
        active.can_customer_cancel = ActiveValue::Set(i8::from(can_cancel));
    }
    let updated = active.update(txn).await.map_err(map_db_error_to_status)?;
    if !keep_workflow {
        set_fulfillment_status(txn, order_id, &status).await?;
    }
    info!(
        order_id,
        shipment_id,
        shiprocket_status_id = id,
        "courier update recorded"
    );
    if may_stay_unresolved(id) && !repeated {
        record_event(txn, order_id, COURIER_WAITING, status.label).await?;
    }
    apply_to_order(txn, &updated, id, &status, repeated).await?;
    Ok(updated)
}

/// Repeating this for an order that already reached the result changes nothing.
async fn apply_to_order(
    txn: &DatabaseTransaction,
    shipment: &shipments::Model,
    status_id: i32,
    status: &CourierStatus,
    repeated: bool,
) -> Result<(), TonicStatus> {
    let order_id = shipment.order_id;
    let order = order_status_name(txn, order_id).await?;
    let order = order.as_deref().unwrap_or_default();
    let closed = matches!(order, "cancelled" | "refunded");
    let advice = match status.effect {
        CourierEffect::None => {
            if status.stage == CourierStage::WithCourier {
                tell_admin_if_order_is_closed(txn, shipment).await?;
                move_order_to_shipped(txn, order_id).await?;
            }
            None
        }
        CourierEffect::Delivered => {
            if closed || matches!(order, "cancel_pending_logistics" | "needs_review") {
                Some(format!(
                    "The order is \"{order}\", but the parcel was delivered. Nothing was changed \
                     or refunded. Contact the customer and decide."
                ))
            } else {
                move_order_to_delivered(txn, order_id).await?;
                None
            }
        }
        CourierEffect::ReturnedToUs if closed => None,
        CourierEffect::ReturnedToUs => {
            // A parcel that came back keeps its coupon use; an order we cancelled does not.
            if order == "cancel_pending_logistics" {
                release_coupon_use(txn, order_id).await?;
            }
            cancel_and_settle(txn, order_id).await?
        }
        CourierEffect::Cancelled if closed => None,
        CourierEffect::Cancelled if order == "cancel_pending_logistics" => {
            release_coupon_use(txn, order_id).await?;
            cancel_and_settle(txn, order_id).await?
        }
        CourierEffect::Cancelled => Some(
            "We did not ask for this. Shiprocket cancels a shipment itself when the pickup never \
             happened. The order is still open and was not refunded. To ship it again, book it again \
             in Shiprocket, then enter the new tracking number under \"Edit shipment\" on the order \
             page. Otherwise cancel the order."
                .to_string(),
        ),
        CourierEffect::NeedsAdmin if status_id == 14 => Some(
            "Shiprocket says the return was received, but never said it was delivered to you. \
             Nothing was refunded or restocked. Check that you have the parcel."
                .to_string(),
        ),
        CourierEffect::NeedsAdmin => Some(
            "Nothing was refunded or restocked. Check it in Shiprocket and contact the customer."
                .to_string(),
        ),
    };
    match advice {
        Some(advice) if !repeated => alert_admin(txn, shipment, status, &advice, false).await,
        _ => Ok(()),
    }
}

/// Once per order: its parcel is with the courier although the order is cancelled or refunded.
async fn tell_admin_if_order_is_closed(
    txn: &DatabaseTransaction,
    shipment: &shipments::Model,
) -> Result<(), TonicStatus> {
    const TOLD: &str = "closed_order_parcel_moving";
    let order_id = shipment.order_id;
    let order = order_status_name(txn, order_id).await?.unwrap_or_default();
    if !order_is_closed(&order) || count_events(txn, order_id, TOLD).await? > 0 {
        return Ok(());
    }
    let advice = format!(
        "The order is \"{order}\", but the courier has the parcel. Nothing was changed. Ask \
         Shiprocket to stop it or send it back."
    );
    record_event(txn, order_id, TOLD, &advice).await?;
    let awb = shipment.awb_code.as_deref().unwrap_or_default();
    alert_shipment_problem(txn, order_id, "Closed order is on its way", awb, &advice).await
}

/// Cancels the order, restocks it and queues the refund. Returns what an admin must know if the
/// order cannot be cancelled any more.
async fn cancel_and_settle(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<Option<String>, TonicStatus> {
    match ensure_local_order_cancelled(txn, order_id).await {
        Ok(_) => {
            cancellation_saga::run_order_settlement(txn, order_id).await?;
            Ok(None)
        }
        Err(e) if e.code() == tonic::Code::InvalidArgument => {
            warn!(order_id, error = %e, "order cannot be cancelled after the courier update");
            Ok(Some(
                "The order could not be cancelled from its current status, so nothing was \
                 refunded or restocked. Check the order."
                    .to_string(),
            ))
        }
        Err(e) => Err(e),
    }
}

async fn alert_admin(
    txn: &DatabaseTransaction,
    shipment: &shipments::Model,
    status: &CourierStatus,
    advice: &str,
    only_once: bool,
) -> Result<(), TonicStatus> {
    let order_id = shipment.order_id;
    let awb = shipment.awb_code.clone().unwrap_or_default();
    if only_once {
        let sent = txn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"SELECT 1 FROM OutboxEvents
                   WHERE event_type = ? AND aggregate_id = ?
                     AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.kind')) = 'shipment_problem'
                     AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.awb')) = ?
                     AND JSON_UNQUOTE(JSON_EXTRACT(payload, '$.status')) = ?
                   LIMIT 1"#,
                [
                    ADMIN_ORDER_EMAIL.into(),
                    order_id.to_string().into(),
                    awb.clone().into(),
                    status.label.into(),
                ],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        if sent.is_some() {
            return Ok(());
        }
    }
    let order = orders::Entity::find_by_id(order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Order not found"))?;
    let alert = AdminAlert::ShipmentProblem {
        status: status.label.to_string(),
        awb,
        advice: advice.to_string(),
    };
    enqueue_admin_alert_required(txn, order_id, order.user_id, &alert).await
}

async fn order_status_name(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<Option<String>, TonicStatus> {
    let order = orders::Entity::find_by_id(order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| TonicStatus::not_found("Order not found"))?;
    order_state_machine::get_status_name(txn, order.status_id).await
}

async fn set_fulfillment_status(
    txn: &DatabaseTransaction,
    order_id: i64,
    status: &CourierStatus,
) -> Result<(), TonicStatus> {
    let value = match (status.stage, &status.shipment) {
        (_, ShipmentStatus::Delivered) => "delivered",
        (CourierStage::Returning, _) => "rto",
        (_, ShipmentStatus::PickedUp) => "pickup_completed",
        (CourierStage::WithCourier, _) => "in_transit",
        (CourierStage::BeforePickup, _) => "booked",
    };
    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        "UPDATE Orders SET fulfillment_status = ?, updated_at = UTC_TIMESTAMP() WHERE OrderID = ?",
        [value.into(), order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;
    Ok(())
}

/// Moves the order if the step is allowed from where it is; otherwise it stays as it is.
async fn step_order(
    txn: &DatabaseTransaction,
    order_id: i64,
    to: OrderState,
    event: &str,
    message: &str,
) -> Result<(), TonicStatus> {
    let name = to.as_status_name();
    if let Err(e) = order_state_machine::transition_order_status(
        txn,
        order_id,
        to,
        event,
        "system",
        Some(message),
        None,
    )
    .await
    {
        if is_deadlock_status(&e) {
            return Err(e); // MySQL has undone the whole update, so it must start again.
        }
        if e.code() != tonic::Code::InvalidArgument {
            warn!(order_id, to = %name, error = %e, "courier update: failed to move the order");
        }
    }
    Ok(())
}

async fn move_order_to_shipped(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    // A paid order passes through "processing" first.
    for to in [OrderState::Processing, OrderState::Shipped] {
        let message = "Shipment handed to courier";
        step_order(txn, order_id, to, "shiprocket_handover", message).await?;
    }
    Ok(())
}

async fn move_order_to_delivered(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<(), TonicStatus> {
    move_order_to_shipped(txn, order_id).await?;
    step_order(
        txn,
        order_id,
        OrderState::Delivered,
        "shiprocket_delivered",
        "Shipment marked delivered by courier",
    )
    .await
}

fn finished_as(status: &ShipmentStatus) -> &'static str {
    match status {
        ShipmentStatus::Delivered => "delivered",
        ShipmentStatus::RtoDelivered => "returned to you",
        _ => "cancelled",
    }
}

fn set_reported_status(active: &mut shipments::ActiveModel, id: i32, update: &CourierUpdate) {
    let label = update
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| shiprocket_status_label_for_id(id), String::from);
    active.shiprocket_status_id = ActiveValue::Set(Some(id));
    active.shiprocket_status_label =
        ActiveValue::Set(Some(label.chars().take(MAX_LABEL_CHARS).collect()));
    set_scans(active, Some(id), update);
}

/// Stores the scan history. An update that only has a time is added as one scan, so that later
/// updates can be compared with it. Returns whether anything changed.
fn set_scans(
    active: &mut shipments::ActiveModel,
    status_id: Option<i32>,
    update: &CourierUpdate,
) -> bool {
    if let Some(scans) = update.scans.clone() {
        active.tracking_events = ActiveValue::Set(Some(scans));
        return true;
    }
    let (Some(id), Some(at)) = (status_id, update.at) else {
        return false;
    };
    let mut scans = match active.tracking_events.as_ref() {
        Some(JsonVal::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    scans.push(json!({
        "date": at.format("%Y-%m-%d %H:%M:%S").to_string(),
        "activity": shiprocket_status_label_for_id(id),
        "sr-status": id.to_string(),
    }));
    active.tracking_events = ActiveValue::Set(Some(JsonVal::Array(scans)));
    true
}

fn is_older(shipment: &shipments::Model, update: &CourierUpdate) -> bool {
    match (
        update.at,
        latest_scan_time(shipment.tracking_events.as_ref()),
    ) {
        (Some(new), Some(known)) => new < known,
        _ => false,
    }
}

/// True if the update would move the parcel back to an earlier stage. Only a parcel on its way
/// back can turn around, and only when the update is known to be newer.
fn goes_back(shipment: &shipments::Model, next: &CourierStatus, update: &CourierUpdate) -> bool {
    let current = current_stage(shipment);
    if next.stage >= current {
        return false;
    }
    let newer = matches!(
        (update.at, latest_scan_time(shipment.tracking_events.as_ref())),
        (Some(new), Some(known)) if new > known
    );
    !(newer && current == CourierStage::Returning && next.stage == CourierStage::WithCourier)
}

fn current_stage(shipment: &shipments::Model) -> CourierStage {
    if let Some(status) = shipment.shiprocket_status_id.and_then(courier_status) {
        return status.stage;
    }
    match shipment.shipment_status {
        ShipmentStatus::PickedUp
        | ShipmentStatus::InTransit
        | ShipmentStatus::OutForDelivery
        | ShipmentStatus::Delivered
        | ShipmentStatus::Lost => CourierStage::WithCourier,
        ShipmentStatus::RtoInitiated | ShipmentStatus::RtoDelivered => CourierStage::Returning,
        _ => CourierStage::BeforePickup,
    }
}

/// Shiprocket writes Indian time without an offset, in two formats.
fn parse_shiprocket_time(raw: &str) -> Option<NaiveDateTime> {
    let raw = raw.trim();
    ["%Y-%m-%d %H:%M:%S", "%d %m %Y %H:%M:%S"]
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(raw, format).ok())
}

pub fn latest_scan_time(scans: Option<&JsonVal>) -> Option<NaiveDateTime> {
    scans?
        .as_array()?
        .iter()
        .filter_map(|scan| parse_shiprocket_time(scan.get("date")?.as_str()?))
        .max()
}

fn to_utc(at: Option<NaiveDateTime>) -> DateTime<Utc> {
    let now = Utc::now();
    let ist = chrono::Duration::minutes(5 * 60 + 30);
    at.and_then(|t| t.checked_sub_signed(ist))
        .map_or(now, |t| t.and_utc().min(now))
}

/// A text field that Shiprocket may also send as a number.
fn json_text(item: &JsonVal, key: &str) -> Option<String> {
    let text = match item.get(key)? {
        JsonVal::String(s) => s.trim().to_string(),
        JsonVal::Number(n) => n.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// True for messages that are not about one of our sales: Shiprocket's setup test, and return
/// orders (an exchange coming back from the customer).
pub fn is_not_a_sale_update(item: &JsonVal) -> bool {
    json_text(item, "awb").as_deref() == Some(SETUP_TEST_AWB)
        || json_text(item, "is_return").as_deref() == Some("1")
        || item.get("is_return").and_then(JsonVal::as_bool) == Some(true)
}

/// Resolve webhook JSON: single object, or `shipments` / `shipment` / top-level array.
pub fn flatten_shiprocket_webhook_items(payload: &JsonVal) -> Vec<JsonVal> {
    if let Some(arr) = payload.as_array() {
        return arr.clone();
    }
    if let Some(arr) = payload.get("shipments").and_then(|x| x.as_array()) {
        return arr.clone();
    }
    if let Some(one) = payload.get("shipment") {
        return vec![one.clone()];
    }
    vec![payload.clone()]
}

pub async fn find_shipment_for_shiprocket_event(
    txn: &DatabaseTransaction,
    item: &JsonVal,
) -> Result<Option<shipments::Model>, TonicStatus> {
    let awb = json_text(item, "awb").or_else(|| json_text(item, "awb_code"));
    // A parcel that was booked again keeps our references, but has another tracking number.
    let same_parcel = |m: shipments::Model| {
        let ours = m.awb_code.as_deref().map(str::trim).unwrap_or_default();
        match awb.as_deref() {
            Some(theirs) if !ours.is_empty() && !ours.eq_ignore_ascii_case(theirs) => {
                info!(
                    order_id = m.order_id,
                    awb = theirs,
                    "courier update ignored: it is for another tracking number"
                );
                None
            }
            _ => Some(m),
        }
    };
    // `shiprocket_order_id` holds Shiprocket's shipment number, and
    // `shiprocket_external_order_id` its order number.
    let references = [
        ("shipment_id", shipments::Column::ShiprocketOrderId),
        ("sr_order_id", shipments::Column::ShiprocketExternalOrderId),
    ];
    let order_ref = item
        .get("order_id")
        .and_then(|x| x.as_str())
        .or_else(|| item.get("channel_order_id").and_then(|x| x.as_str()))
        .or_else(|| item.get("reference_number").and_then(|x| x.as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    if let Some(a) = awb.as_deref() {
        if let Some(m) = shipments::Entity::find()
            .filter(shipments::Column::AwbCode.eq(a))
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
        {
            return Ok(Some(m));
        }
    }
    for (key, column) in references {
        let Some(id) = json_text(item, key) else {
            continue;
        };
        if let Some(m) = shipments::Entity::find()
            .filter(column.eq(id))
            .one(txn)
            .await
            .map_err(map_db_error_to_status)?
        {
            return Ok(same_parcel(m));
        }
    }
    if let Some(ref_id) = order_ref {
        let mut resolved_order_id = parse_local_order_id_from_ref(&ref_id);
        if resolved_order_id.is_none() {
            let pref = ref_id.trim().to_ascii_uppercase();
            if !pref.is_empty() {
                if let Some(row) = orders::Entity::find()
                    .filter(orders::Column::PublicOrderRef.eq(pref))
                    .one(txn)
                    .await
                    .map_err(map_db_error_to_status)?
                {
                    resolved_order_id = Some(row.order_id);
                }
            }
        }
        if let Some(order_id) = resolved_order_id {
            if let Some(m) = shipments::Entity::find()
                .filter(shipments::Column::OrderId.eq(order_id))
                .order_by_desc(shipments::Column::ShipmentId)
                .one(txn)
                .await
                .map_err(map_db_error_to_status)?
            {
                return Ok(same_parcel(m));
            }
        }
    }
    Ok(None)
}

fn parse_local_order_id_from_ref(raw: &str) -> Option<i64> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(n) = t.parse::<i64>() {
        return Some(n);
    }
    let upper = t.to_uppercase();
    if let Some(rest) = upper.strip_prefix("SUD-") {
        if let Ok(n) = rest.parse::<i64>() {
            return Some(n);
        }
    }
    None
}

/// Reads the shipment's own status. `current_status_id` is the order's, from another list.
pub fn extract_scan_from_webhook_item(
    item: &JsonVal,
) -> (Option<i32>, Option<String>, Option<JsonVal>) {
    let status_id = parse_shiprocket_status_id(item.get("shipment_status_id"));
    let label = item
        .get("shipment_status")
        .and_then(|x| x.as_str())
        .map(std::string::ToString::to_string);
    let scan = item
        .get("shipment_track")
        .or_else(|| item.get("scans"))
        .filter(|x| x.as_array().is_some_and(|rows| !rows.is_empty()))
        .cloned();
    (status_id, label, scan)
}

#[cfg(test)]
mod tests {
    use super::{
        extract_scan_from_webhook_item, flatten_shiprocket_webhook_items,
        parse_local_order_id_from_ref,
    };
    use serde_json::json;

    #[test]
    fn flatten_handles_top_level_array() {
        let payload = json!([{ "awb": "AWB1" }, { "awb": "AWB2" }]);
        let items = flatten_shiprocket_webhook_items(&payload);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["awb"], "AWB1");
    }

    #[test]
    fn flatten_handles_shipments_array_wrapper() {
        let payload = json!({ "shipments": [{ "awb": "AWB1" }] });
        let items = flatten_shiprocket_webhook_items(&payload);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["awb"], "AWB1");
    }

    #[test]
    fn flatten_handles_singular_shipment_wrapper() {
        let payload = json!({ "shipment": { "awb": "AWB1" } });
        let items = flatten_shiprocket_webhook_items(&payload);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["awb"], "AWB1");
    }

    #[test]
    fn flatten_falls_back_to_bare_object() {
        let payload = json!({ "awb": "AWB1" });
        let items = flatten_shiprocket_webhook_items(&payload);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["awb"], "AWB1");
    }

    #[test]
    fn extract_scan_prefers_shipment_status_id_over_current_status_id() {
        let item = json!({ "shipment_status_id": 7, "current_status_id": 42 });
        let (status_id, _, _) = extract_scan_from_webhook_item(&item);
        assert_eq!(status_id, Some(7));
    }

    #[test]
    fn extract_scan_never_uses_the_order_status_list() {
        let item = json!({ "current_status_id": 42, "current_status": "ARCHIVED" });
        let (status_id, label, _) = extract_scan_from_webhook_item(&item);
        assert_eq!((status_id, label), (None, None));
    }

    #[test]
    fn extract_scan_accepts_a_number_sent_as_text() {
        let item = json!({ "shipment_status_id": " 18 " });
        assert_eq!(extract_scan_from_webhook_item(&item).0, Some(18));
        let item = json!({ "shipment_status_id": "NA" });
        assert_eq!(extract_scan_from_webhook_item(&item).0, None);
    }

    #[test]
    fn extract_scan_reads_label_and_track_array() {
        let item = json!({
            "shipment_status": "Delivered",
            "shipment_track": [{ "date": "2026-01-01", "status": "Delivered" }],
        });
        let (_, label, scan) = extract_scan_from_webhook_item(&item);
        assert_eq!(label, Some("Delivered".to_string()));
        assert!(scan.unwrap().is_array());
    }

    #[test]
    fn extract_scan_ignores_non_array_scans_field() {
        let item = json!({ "scans": "not-an-array" });
        let (_, _, scan) = extract_scan_from_webhook_item(&item);
        assert_eq!(scan, None);
    }

    #[test]
    fn extract_scan_returns_none_when_no_status_fields_present() {
        let item = json!({ "unrelated": true });
        let (status_id, label, scan) = extract_scan_from_webhook_item(&item);
        assert_eq!(status_id, None);
        assert_eq!(label, None);
        assert_eq!(scan, None);
    }

    #[test]
    fn parse_local_order_id_accepts_plain_integer() {
        assert_eq!(parse_local_order_id_from_ref("123"), Some(123));
    }

    #[test]
    fn parse_local_order_id_accepts_sud_prefix_case_insensitively() {
        assert_eq!(parse_local_order_id_from_ref("sud-456"), Some(456));
        assert_eq!(parse_local_order_id_from_ref("SUD-456"), Some(456));
    }

    #[test]
    fn parse_local_order_id_rejects_empty_or_garbage() {
        assert_eq!(parse_local_order_id_from_ref(""), None);
        assert_eq!(parse_local_order_id_from_ref("   "), None);
        assert_eq!(parse_local_order_id_from_ref("not-an-order-ref"), None);
    }
}
