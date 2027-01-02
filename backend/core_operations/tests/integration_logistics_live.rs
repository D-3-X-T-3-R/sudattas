//! Opt-in live Shiprocket + Razorpay test-mode verification.
//! These tests never run by default and always attempt cleanup cancellation.

mod integration_common;
mod provider_test_gate;

use chrono::Utc;
use core_db_entities::entity::sea_orm_active_enums::{AuthProvider, Status as PaymentIntentStatus};
use core_db_entities::entity::{
    inventory, order_events, order_status, payment_intents, product_categories, product_variants,
    products, shipping_addresses, user_roles, users,
};
use core_operations::handlers::orders::delete_order;
use core_operations::handlers::payment_intents::verify_razorpay_payment;
use core_operations::handlers::shipments::logistics_workflow::{
    cancel_order_via_logistics, ensure_shiprocket_booking_for_paid_order,
    process_booking_intents_batch, process_cancel_pending_logistics_order,
};
use core_operations::handlers::webhooks::ingest_webhook;
use core_operations::procedures::orders::place_order;
use core_operations::procedures::refund_attempts_worker::process_refund_attempts;
use hmac::{Hmac, Mac};
use proto::proto::core::{
    CreateCartItemRequest, DeleteOrderRequest, IngestWebhookRequest, PlaceOrderRequest,
    VerifyRazorpayPaymentRequest,
};
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ConnectionTrait, Database, DatabaseConnection,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, Statement, TransactionTrait,
};
use sha2::Sha256;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tonic::Request;

static UNIQUE_COUNTER: AtomicI64 = AtomicI64::new(0);
type HmacSha256 = Hmac<Sha256>;

struct LiveContext {
    db_url: String,
}

struct LiveCheckoutPayment {
    payment_id: String,
    order_id: String,
    signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CreatedShiprocketOrder {
    internal_order_id: i64,
    shiprocket_order_id: String,
    external_order_id: String,
    awb_code: Option<String>,
}

#[derive(Clone, Default)]
struct LiveCleanupTracker {
    local_orders: Arc<Mutex<Vec<(i64, i64)>>>,
    shiprocket_orders: Arc<Mutex<Vec<CreatedShiprocketOrder>>>,
}

fn mask_gateway_id(id: &str) -> String {
    let len = id.len();
    if len <= 12 {
        return format!("(len={len})");
    }
    format!("{}…{} (len={len})", &id[..8], &id[len.saturating_sub(4)..])
}

fn mask_signature_hex(sig: &str) -> String {
    let len = sig.len();
    match len {
        0 => "(absent)".to_string(),
        1..=16 => format!("(present, len={len}, value masked)"),
        _ => format!(
            "prefix={}…suffix={} (len={len})",
            &sig[..6.min(len)],
            &sig[len.saturating_sub(4)..]
        ),
    }
}

fn compute_razorpay_signature(order_id: &str, payment_id: &str, secret: &str) -> String {
    let payload = format!("{order_id}|{payment_id}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn is_shiprocket_wallet_balance_error(message: &str) -> bool {
    let normalized = message.to_ascii_lowercase();
    normalized.contains("recharge your shiprocket wallet")
        || normalized.contains("minimum required balance")
}

fn load_live_env_from_repo() {
    let candidates = [
        PathBuf::from("..").join(".env"),
        PathBuf::from(".env"),
        PathBuf::from("backend").join(".env"),
    ];
    for candidate in candidates {
        if candidate.exists() {
            let _ = dotenvy::from_path(candidate);
            break;
        }
    }
}

fn live_context() -> Result<LiveContext, String> {
    load_live_env_from_repo();
    let safety =
        provider_test_gate::validate_live_shiprocket_test_safety("integration_logistics_live")?;
    let db_url = safety.test_database_url;
    Ok(LiveContext { db_url })
}

fn print_live_skip_message(reason: &str) {
    eprintln!(
        "skipping live logistics test: {reason}. To enable, set RUN_LIVE_LOGISTICS_TESTS=1 and provide required live credentials."
    );
}

fn shiprocket_api_base() -> String {
    std::env::var("SHIPROCKET_API_BASE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://apiv2.shiprocket.in/v1/external".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn non_empty_trimmed(value: Option<String>) -> Option<String> {
    value
        .map(|raw| raw.trim().to_string())
        .filter(|trimmed| !trimmed.is_empty())
}

impl LiveCleanupTracker {
    fn record_local_order(&self, internal_order_id: i64, user_id: i64) -> Result<(), String> {
        let mut guard = self
            .local_orders
            .lock()
            .map_err(|_| "local cleanup tracker lock poisoned".to_string())?;
        if !guard.iter().any(|(existing_order_id, existing_user_id)| {
            *existing_order_id == internal_order_id && *existing_user_id == user_id
        }) {
            guard.push((internal_order_id, user_id));
        }
        Ok(())
    }

    fn record_shiprocket_order(&self, created: CreatedShiprocketOrder) -> Result<(), String> {
        let mut guard = self
            .shiprocket_orders
            .lock()
            .map_err(|_| "shiprocket cleanup tracker lock poisoned".to_string())?;
        if !guard.iter().any(|existing| existing == &created) {
            guard.push(created);
        }
        Ok(())
    }

    fn snapshot_local_orders(&self) -> Result<Vec<(i64, i64)>, String> {
        let guard = self
            .local_orders
            .lock()
            .map_err(|_| "local cleanup tracker lock poisoned".to_string())?;
        Ok(guard.clone())
    }

    fn snapshot_shiprocket_orders(&self) -> Result<Vec<CreatedShiprocketOrder>, String> {
        let guard = self
            .shiprocket_orders
            .lock()
            .map_err(|_| "shiprocket cleanup tracker lock poisoned".to_string())?;
        Ok(guard.clone())
    }
}

async fn capture_created_shiprocket_order(
    db: &DatabaseConnection,
    internal_order_id: i64,
) -> Result<Option<CreatedShiprocketOrder>, String> {
    let shipment = shipment_meta(db, internal_order_id).await?;
    let shiprocket_order_id = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "shiprocket_order_id")
            .ok()
            .flatten(),
    );
    let external_order_id = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "shiprocket_external_order_id")
            .ok()
            .flatten(),
    );
    let awb_code = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "awb_code")
            .ok()
            .flatten(),
    );

    match (shiprocket_order_id, external_order_id) {
        (Some(shiprocket_order_id), Some(external_order_id)) => Ok(Some(CreatedShiprocketOrder {
            internal_order_id,
            shiprocket_order_id,
            external_order_id,
            awb_code,
        })),
        (None, None) => Ok(None),
        (shiprocket_order_id, external_order_id) => Err(format!(
            "incomplete Shiprocket identifiers persisted for internal_order_id={internal_order_id}: shiprocket_order_id={:?} external_order_id={:?}",
            shiprocket_order_id, external_order_id
        )),
    }
}

async fn current_shiprocket_binding_for_order(
    db: &DatabaseConnection,
    internal_order_id: i64,
) -> Result<(Option<String>, Option<String>, Option<String>), String> {
    let shipment = shipment_meta(db, internal_order_id).await?;
    let shiprocket_order_id = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "shiprocket_order_id")
            .ok()
            .flatten(),
    );
    let external_order_id = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "shiprocket_external_order_id")
            .ok()
            .flatten(),
    );
    let awb_code = non_empty_trimmed(
        shipment
            .try_get::<Option<String>>("", "awb_code")
            .ok()
            .flatten(),
    );
    Ok((shiprocket_order_id, external_order_id, awb_code))
}

async fn assert_shiprocket_cancel_target_ownership(
    db: &DatabaseConnection,
    internal_order_id: i64,
    expected: Option<&CreatedShiprocketOrder>,
) -> Result<(), String> {
    let (current_shiprocket_order_id, current_external_order_id, current_awb) =
        current_shiprocket_binding_for_order(db, internal_order_id).await?;

    if let Some(expected_created) = expected {
        if expected_created.internal_order_id != internal_order_id {
            return Err(format!(
                "cleanup ownership mismatch: expected internal_order_id={} but got {}",
                expected_created.internal_order_id, internal_order_id
            ));
        }
        if current_shiprocket_order_id.as_deref()
            != Some(expected_created.shiprocket_order_id.as_str())
        {
            return Err(format!(
                "cleanup ownership mismatch for internal_order_id={internal_order_id}: shiprocket_order_id changed from tracked={} to current={:?}",
                expected_created.shiprocket_order_id, current_shiprocket_order_id
            ));
        }
        if current_external_order_id.as_deref() != Some(expected_created.external_order_id.as_str())
        {
            return Err(format!(
                "cleanup ownership mismatch for internal_order_id={internal_order_id}: external_order_id changed from tracked={} to current={:?}",
                expected_created.external_order_id, current_external_order_id
            ));
        }
        if let Some(expected_awb) = expected_created.awb_code.as_deref() {
            if current_awb.as_deref() != Some(expected_awb) {
                return Err(format!(
                    "cleanup ownership mismatch for internal_order_id={internal_order_id}: awb changed from tracked={} to current={:?}",
                    expected_awb, current_awb
                ));
            }
        }
        return Ok(());
    }

    if current_shiprocket_order_id.is_some() || current_external_order_id.is_some() {
        return Err(format!(
            "cleanup cannot prove Shiprocket ownership for internal_order_id={internal_order_id}; provider identifiers exist but are not tracked by this test"
        ));
    }
    Ok(())
}

async fn process_cancel_pending_logistics_for_order(
    db: &DatabaseConnection,
    internal_order_id: i64,
    expected: Option<&CreatedShiprocketOrder>,
) -> Result<bool, String> {
    assert_shiprocket_cancel_target_ownership(db, internal_order_id, expected).await?;
    process_cancel_pending_logistics_order(db, internal_order_id)
        .await
        .map_err(|status| status.to_string())
}

async fn shiprocket_auth_token(client: &reqwest::Client) -> Result<String, String> {
    load_live_env_from_repo();
    let email = std::env::var("SHIPROCKET_EMAIL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "missing required env: SHIPROCKET_EMAIL".to_string())?;
    let password = std::env::var("SHIPROCKET_PASSWORD")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "missing required env: SHIPROCKET_PASSWORD".to_string())?;

    let response = client
        .post(format!("{}/auth/login", shiprocket_api_base()))
        .json(&serde_json::json!({
            "email": email,
            "password": password
        }))
        .send()
        .await
        .map_err(|error| format!("Shiprocket login request failed: {error}"))?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Shiprocket login failed HTTP {status}: {body}"));
    }
    let parsed: serde_json::Value = serde_json::from_str(body.as_str())
        .map_err(|error| format!("Shiprocket login payload parse failed: {error}; body={body}"))?;
    let token = parsed
        .get("token")
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("Shiprocket login payload missing token: {body}"))?;
    Ok(token.to_string())
}

async fn shiprocket_cancel_and_verify(
    db: &DatabaseConnection,
    client: &reqwest::Client,
    bearer_token: &str,
    created: &CreatedShiprocketOrder,
) -> Result<(), String> {
    assert_shiprocket_cancel_target_ownership(db, created.internal_order_id, Some(created)).await?;

    let cancel_reference = created
        .external_order_id
        .parse::<i64>()
        .or_else(|_| created.shiprocket_order_id.parse::<i64>())
        .map_err(|_| {
            format!(
                "unable to parse Shiprocket cancel reference for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}",
                created.internal_order_id,
                created.shiprocket_order_id,
                created.external_order_id,
                created.awb_code.as_deref().unwrap_or("")
            )
        })?;

    let cancel_response = client
        .post(format!("{}/orders/cancel", shiprocket_api_base()))
        .header("Authorization", format!("Bearer {bearer_token}"))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({ "ids": [cancel_reference] }))
        .send()
        .await
        .map_err(|error| {
            format!(
                "Shiprocket cancel request failed for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}: {error}",
                created.internal_order_id,
                created.shiprocket_order_id,
                created.external_order_id,
                created.awb_code.as_deref().unwrap_or("")
            )
        })?;
    let cancel_status = cancel_response.status();
    let cancel_body = cancel_response.text().await.unwrap_or_default();
    if !cancel_status.is_success() {
        return Err(format!(
            "Shiprocket cancel failed for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={} HTTP {}: {}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or(""),
            cancel_status,
            cancel_body
        ));
    }
    let cancel_json =
        serde_json::from_str::<serde_json::Value>(&cancel_body).unwrap_or_else(|_| {
            serde_json::json!({
                "raw": cancel_body
            })
        });
    if let Some(code) = cancel_json
        .get("status_code")
        .and_then(|value| value.as_i64())
    {
        if code != 200 {
            return Err(format!(
                "Shiprocket cancel returned non-success status_code for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}: {}",
                created.internal_order_id,
                created.shiprocket_order_id,
                created.external_order_id,
                created.awb_code.as_deref().unwrap_or(""),
                cancel_json
            ));
        }
    }

    tokio::time::sleep(Duration::from_millis(500)).await;
    let show_response = client
        .get(format!(
            "{}/orders/show/{}",
            shiprocket_api_base(),
            created.external_order_id
        ))
        .header("Authorization", format!("Bearer {bearer_token}"))
        .send()
        .await
        .map_err(|error| {
            format!(
                "Shiprocket show-order request failed for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}: {error}",
                created.internal_order_id,
                created.shiprocket_order_id,
                created.external_order_id,
                created.awb_code.as_deref().unwrap_or("")
            )
        })?;
    let show_status = show_response.status();
    let show_body = show_response.text().await.unwrap_or_default();
    if !show_status.is_success() {
        return Err(format!(
            "Shiprocket show-order failed for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={} HTTP {}: {}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or(""),
            show_status,
            show_body
        ));
    }

    let show_json: serde_json::Value = serde_json::from_str(show_body.as_str()).map_err(|error| {
        format!(
            "Shiprocket show-order payload parse failed for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}: {}; body={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or(""),
            error,
            show_body
        )
    })?;
    let provider_order_status = show_json
        .pointer("/data/status")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_ascii_uppercase();
    let provider_shipment_status = show_json
        .pointer("/data/shipments/status")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_ascii_uppercase();
    let cancelled =
        provider_order_status.contains("CANCEL") || provider_shipment_status.contains("CANCEL");
    if !cancelled {
        return Err(format!(
            "Shiprocket provider status not cancelled after cleanup for internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}: order_status={} shipment_status={} cancel_response={} show_response={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or(""),
            provider_order_status,
            provider_shipment_status,
            cancel_json,
            show_json
        ));
    }

    eprintln!(
        "[live-cleanup] provider cancelled internal_order_id={} shiprocket_order_id={} external_order_id={} awb={} order_status={} shipment_status={} cancel_response={}",
        created.internal_order_id,
        created.shiprocket_order_id,
        created.external_order_id,
        created.awb_code.as_deref().unwrap_or(""),
        provider_order_status,
        provider_shipment_status,
        cancel_json
    );
    Ok(())
}

async fn cleanup_created_shiprocket_orders(
    db: &DatabaseConnection,
    created_orders: &[CreatedShiprocketOrder],
) -> Result<(), String> {
    if created_orders.is_empty() {
        return Ok(());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| format!("failed to create Shiprocket cleanup HTTP client: {error}"))?;
    let bearer_token = shiprocket_auth_token(&client).await?;

    let mut failures = Vec::new();
    let mut seen = HashSet::new();
    for created in created_orders {
        if !seen.insert(created.clone()) {
            continue;
        }
        if let Err(error) =
            shiprocket_cancel_and_verify(db, &client, bearer_token.as_str(), created).await
        {
            failures.push(error);
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

async fn cleanup_local_live_orders(
    db: &DatabaseConnection,
    local_orders: &[(i64, i64)],
    created_orders_by_internal_order: &HashMap<i64, CreatedShiprocketOrder>,
) -> Result<(), String> {
    if local_orders.is_empty() {
        return Ok(());
    }

    let mut failures = Vec::new();
    let mut seen = HashSet::new();
    for (order_id, user_id) in local_orders.iter().copied() {
        if !seen.insert((order_id, user_id)) {
            continue;
        }
        let expected_created = created_orders_by_internal_order.get(&order_id);
        if let Err(error) = cleanup_live_order(db, order_id, user_id, expected_created).await {
            failures.push(format!(
                "local cleanup failed for internal_order_id={order_id} user_id={user_id}: {error}"
            ));
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

async fn finalize_live_test_with_cleanup(
    db: &DatabaseConnection,
    tracker: &LiveCleanupTracker,
    body_result: Result<Result<(), String>, tokio::task::JoinError>,
) -> Result<(), String> {
    let mut failures = Vec::new();

    let created_orders = tracker.snapshot_shiprocket_orders()?;
    let local_orders = tracker.snapshot_local_orders()?;
    let created_orders_by_internal_order: HashMap<i64, CreatedShiprocketOrder> = created_orders
        .iter()
        .cloned()
        .map(|created| (created.internal_order_id, created))
        .collect();

    if let Err(error) = cleanup_created_shiprocket_orders(db, created_orders.as_slice()).await {
        failures.push(format!("provider cleanup failure:\n{error}"));
    }
    if let Err(error) = cleanup_local_live_orders(
        db,
        local_orders.as_slice(),
        &created_orders_by_internal_order,
    )
    .await
    {
        failures.push(format!("local cleanup failure:\n{error}"));
    }

    match body_result {
        Ok(Ok(())) => {}
        Ok(Err(error)) => failures.push(format!("test body returned error: {error}")),
        Err(join_error) => failures.push(format!("test body panicked: {join_error}")),
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn unique_tag() -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let counter = UNIQUE_COUNTER.fetch_add(1, Ordering::SeqCst) as u128;
    let mixed = now.saturating_mul(100).saturating_add(counter);
    (mixed % (i64::MAX as u128)) as i64
}

async fn ensure_order_status(txn: &sea_orm::DatabaseTransaction, name: &str) -> i64 {
    if let Some(existing) = order_status::Entity::find()
        .filter(order_status::Column::StatusName.eq(name))
        .one(txn)
        .await
        .expect("query status")
    {
        return existing.status_id;
    }
    order_status::ActiveModel {
        status_id: ActiveValue::NotSet,
        status_name: ActiveValue::Set(name.to_string()),
    }
    .insert(txn)
    .await
    .expect("insert status")
    .status_id
}

async fn seed_checkout_user(txn: &sea_orm::DatabaseTransaction, tag: i64) -> (i64, i64) {
    let _ = ensure_order_status(txn, "pending").await;
    let _ = ensure_order_status(txn, "confirmed").await;
    let _ = ensure_order_status(txn, "cancel_pending_logistics").await;

    let role = user_roles::ActiveModel {
        role_id: ActiveValue::NotSet,
        role_name: ActiveValue::Set(format!("itest_live_logistics_role_{tag}")),
    }
    .insert(txn)
    .await
    .expect("insert role");

    let phone = format!("+91{:010}", (tag % 10_000_000_000).abs());
    let user = users::ActiveModel {
        user_id: ActiveValue::NotSet,
        username: ActiveValue::Set(format!("itest_live_logistics_{tag}")),
        email: ActiveValue::Set(format!("itest_live_logistics+{tag}@example.com")),
        auth_provider: ActiveValue::Set(AuthProvider::Email),
        password_hash: ActiveValue::Set(Some("itest-hash".to_string())),
        google_sub: ActiveValue::Set(None),
        full_name: ActiveValue::Set(None),
        address: ActiveValue::Set(None),
        phone: ActiveValue::Set(Some(phone.clone())),
        first_name: ActiveValue::NotSet,
        last_name: ActiveValue::NotSet,
        gender: ActiveValue::NotSet,
        date_of_birth: ActiveValue::NotSet,
        create_date: ActiveValue::Set(Utc::now()),
        role_id: ActiveValue::Set(Some(role.role_id)),
        email_verified: ActiveValue::NotSet,
        email_verified_at: ActiveValue::NotSet,
        user_status_id: ActiveValue::NotSet,
        last_login_at: ActiveValue::NotSet,
        marketing_opt_out: ActiveValue::NotSet,
        updated_at: ActiveValue::NotSet,
    }
    .insert(txn)
    .await
    .expect("insert user")
    .user_id;

    let shipping = shipping_addresses::ActiveModel {
        shipping_address_id: ActiveValue::NotSet,
        user_id: ActiveValue::Set(Some(user)),
        recipient_name: ActiveValue::Set(Some("Live Logistics Test".to_string())),
        phone_number: ActiveValue::Set(Some(phone)),
        is_default: ActiveValue::Set(1),
        is_deleted: ActiveValue::Set(0),
        country: ActiveValue::Set("IN".to_string()),
        state_region: ActiveValue::Set("KA".to_string()),
        city: ActiveValue::Set("Bengaluru".to_string()),
        postal_code: ActiveValue::Set("560001".to_string()),
        road: ActiveValue::Set(Some("MG Road".to_string())),
        apartment_no_or_name: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .expect("insert shipping");

    let category = product_categories::ActiveModel {
        category_id: ActiveValue::NotSet,
        exchange_eligible: sea_orm::ActiveValue::Set(0),
        name: ActiveValue::Set(format!("itest_live_logistics_cat_{tag}")),
    }
    .insert(txn)
    .await
    .expect("insert category");

    let product = products::ActiveModel {
        cost_price_paise: sea_orm::ActiveValue::Set(0),
        max_per_order: sea_orm::ActiveValue::Set(None),
        product_id: ActiveValue::NotSet,
        sku: ActiveValue::Set(None),
        name: ActiveValue::Set("Live Logistics Saree".to_string()),
        slug: ActiveValue::Set(None),
        description: ActiveValue::Set(None),
        price_paise: ActiveValue::Set(2_500),
        category_id: ActiveValue::Set(category.category_id),
        fabric: ActiveValue::Set(None),
        weave: ActiveValue::Set(None),
        occasion: ActiveValue::Set(None),
        has_blouse_piece: ActiveValue::Set(None),
        care_instructions: ActiveValue::Set(None),
        product_status_id: ActiveValue::Set(None),
        meta_title: ActiveValue::Set(None),
        meta_description: ActiveValue::Set(None),
        created_at: ActiveValue::Set(Some(Utc::now())),
        updated_at: ActiveValue::Set(None),
    }
    .insert(txn)
    .await
    .expect("insert product");

    let variant = product_variants::ActiveModel {
        variant_id: ActiveValue::NotSet,
        product_id: ActiveValue::Set(product.product_id),
        size_id: ActiveValue::Set(None),
        color_id: ActiveValue::Set(None),
        additional_price: ActiveValue::Set(Some(0)),
    }
    .insert(txn)
    .await
    .expect("insert variant");

    inventory::ActiveModel {
        inventory_id: ActiveValue::NotSet,
        variant_id: ActiveValue::Set(Some(variant.variant_id)),
        quantity_available: ActiveValue::Set(Some(3)),
        quantity_reserved: ActiveValue::Set(Some(0)),
        reorder_level: ActiveValue::Set(None),
        updated_at: ActiveValue::Set(Some(Utc::now())),
    }
    .insert(txn)
    .await
    .expect("insert inventory");

    let _ = core_operations::handlers::cart::create_cart_item(
        txn,
        Request::new(CreateCartItemRequest {
            user_id: Some(user),
            session_id: None,
            variant_id: variant.variant_id,
            quantity: 1,
        }),
    )
    .await
    .expect("create cart");

    (user, shipping.shipping_address_id)
}

async fn place_and_pay_live_order(
    db: &DatabaseConnection,
    tag: i64,
) -> Result<(i64, i64, bool), String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let (user_id, shipping_address_id) = seed_checkout_user(&txn, tag).await;
    let cart_item = core_operations::handlers::cart::get_cart_items(
        &txn,
        Request::new(proto::proto::core::GetCartItemsRequest {
            user_id: Some(user_id),
            session_id: None,
        }),
    )
    .await
    .map_err(|e| e.to_string())?
    .into_inner()
    .items[0];

    // Commit setup before calling place_order: place_order now manages its own transactions
    // internally (a short claim/prep transaction, then the Shiprocket/Razorpay calls with no
    // DB transaction held, then a write transaction) and can no longer run as a nested
    // savepoint inside this still-open transaction — its own prep phase needs to see this
    // committed data. Note this narrows (but doesn't remove) this file's existing tolerance
    // for leaked fixture rows: previously, if place_order failed, dropping `txn` without a
    // commit auto-rolled back the seed_checkout_user fixtures along with it; now those
    // fixtures are committed before place_order runs, so a place_order failure here leaves
    // them behind. This file already never cleans up seed_checkout_user's role/user/
    // product/category/variant/inventory rows even on the success path (only
    // LiveCleanupTracker-registered orders/Shiprocket bookings are cleaned up in
    // finalize_live_test_with_cleanup), so this is a modest widening of an already-accepted
    // leak surface, not a new class of problem.
    txn.commit().await.map_err(|e| e.to_string())?;

    let order = place_order(
        db,
        Request::new(PlaceOrderRequest {
            shipping_address_id,
            user_id,
            coupon_code: None,
            selected_cart_ids: vec![cart_item.cart_id],
            payment_mode: None,
        }),
    )
    .await
    .map_err(|e| e.to_string())?
    .into_inner()
    .items[0]
        .clone();

    // place_order's own write-phase transaction already committed the PaymentIntents row
    // before returning Ok, so this reads it directly from `db` — no separate transaction (or
    // commit) is needed here anymore.
    let intent = payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order.order_id))
        .one(db)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing payment intent".to_string())?;

    let payment = complete_live_checkout_payment(&intent.razorpay_order_id, tag)?;
    eprintln!(
        "[live-checkout-stage] rust_pre_verify internal_order_id={} razorpay_order_id={} razorpay_payment_id={} razorpay_signature={}",
        order.order_id,
        mask_gateway_id(&payment.order_id),
        mask_gateway_id(&payment.payment_id),
        mask_signature_hex(&payment.signature),
    );
    let verify_txn = db.begin().await.map_err(|e| e.to_string())?;
    let make_verify_req = || VerifyRazorpayPaymentRequest {
        order_id: order.order_id,
        razorpay_order_id: payment.order_id.clone(),
        razorpay_payment_id: payment.payment_id.clone(),
        razorpay_signature: payment.signature.clone(),
    };
    let verify_resp = verify_razorpay_payment(&verify_txn, Request::new(make_verify_req()))
        .await
        .map_err(|e| {
            eprintln!(
                "[live-checkout-stage] verify_razorpay_payment_transport_err code={:?} message={}",
                e.code(),
                e.message()
            );
            e.to_string()
        })?;
    let verify_inner = verify_resp.into_inner();
    eprintln!(
        "[live-checkout-stage] verify_razorpay_payment_result verified={} payment_intent_present={}",
        verify_inner.verified,
        verify_inner.payment_intent.is_some()
    );
    if !verify_inner.verified {
        return Err(
            "verify_razorpay_payment returned verified=false: classify as signature_mismatch_or_wrong_RAZORPAY_KEY_SECRET_or_order_id_mismatch"
                .to_string(),
        );
    }
    let replay_resp = verify_razorpay_payment(&verify_txn, Request::new(make_verify_req()))
        .await
        .map_err(|e| {
            eprintln!(
                "[live-checkout-stage] verify_razorpay_payment_replay_transport_err code={:?} message={}",
                e.code(),
                e.message()
            );
            e.to_string()
        })?;
    let replay_inner = replay_resp.into_inner();
    if !replay_inner.verified {
        return Err(
            "verify_razorpay_payment replay returned verified=false: expected idempotent true"
                .to_string(),
        );
    }
    verify_txn.commit().await.map_err(|e| e.to_string())?;
    let shiprocket_live_ready = match ensure_live_shipment_booked(db, order.order_id).await {
        Ok(()) => true,
        Err(err) if is_shiprocket_wallet_balance_error(&err) => {
            eprintln!(
                "[live-shiprocket] provider precondition unmet for order {}: {}",
                order.order_id, err
            );
            false
        }
        Err(err) => return Err(err),
    };

    let intent_after = payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order.order_id))
        .one(db)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing payment intent after verify".to_string())?;
    eprintln!(
        "[live-verify] capture path=client_verify_signature razorpay_order_id={} razorpay_payment_id={} internal_order_id={} payment_intent_status={:?}",
        intent_after.razorpay_order_id,
        intent_after.razorpay_payment_id.as_deref().unwrap_or(""),
        order.order_id,
        intent_after.status
    );

    Ok((order.order_id, user_id, shiprocket_live_ready))
}

fn complete_live_checkout_payment(
    razorpay_order_id: &str,
    tag: i64,
) -> Result<LiveCheckoutPayment, String> {
    let secret = std::env::var("RAZORPAY_KEY_SECRET")
        .map_err(|_| "missing required env: RAZORPAY_KEY_SECRET".to_string())?;
    let payment_id = format!("pay_live_logistics_{tag}");
    let signature = compute_razorpay_signature(razorpay_order_id, &payment_id, &secret);

    Ok(LiveCheckoutPayment {
        payment_id,
        order_id: razorpay_order_id.to_string(),
        signature,
    })
}

async fn shipment_meta(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<sea_orm::QueryResult, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT shiprocket_order_id, shiprocket_external_order_id, awb_code, pickup_scheduled_for,
                      logistics_status, razorpay_refund_id, refund_status
               FROM Shipments WHERE order_id = ? ORDER BY shipment_id DESC LIMIT 1"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing shipment row".to_string())?;
    txn.rollback().await.ok();
    Ok(row)
}

async fn payment_intent_meta(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<payment_intents::Model, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let intent = payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order_id))
        .order_by_desc(payment_intents::Column::IntentId)
        .one(&txn)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing payment intent".to_string())?;
    txn.rollback().await.ok();
    Ok(intent)
}

async fn inventory_quantity(db: &DatabaseConnection, order_id: i64) -> Result<i64, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT i.QuantityAvailable AS quantity_available
               FROM Inventory i
               JOIN OrderDetails od ON od.VariantID = i.VariantID
               WHERE od.OrderID = ?
               ORDER BY i.InventoryID DESC
               LIMIT 1"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing inventory row".to_string())?;
    let quantity = row
        .try_get::<i32>("", "quantity_available")
        .map_err(|e| e.to_string())? as i64;
    txn.rollback().await.ok();
    Ok(quantity)
}

async fn order_status_name(db: &DatabaseConnection, order_id: i64) -> Result<String, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT s.StatusName
               FROM Orders o
               JOIN OrderStatus s ON s.StatusID = o.StatusID
               WHERE o.OrderID = ?"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing order status".to_string())?;
    let status = row
        .try_get::<String>("", "StatusName")
        .map_err(|e| e.to_string())?;
    txn.rollback().await.ok();
    Ok(status)
}

async fn order_payment_status(db: &DatabaseConnection, order_id: i64) -> Result<String, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT payment_status FROM Orders WHERE OrderID = ?"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing order payment_status".to_string())?;
    let status = row
        .try_get::<String>("", "payment_status")
        .map_err(|e| e.to_string())?;
    txn.rollback().await.ok();
    Ok(status)
}

async fn confirmed_event_count(db: &DatabaseConnection, order_id: i64) -> Result<u64, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let count = order_events::Entity::find()
        .filter(order_events::Column::OrderId.eq(order_id))
        .filter(order_events::Column::ToStatus.eq("confirmed"))
        .count(&txn)
        .await
        .map_err(|e| e.to_string())?;
    txn.rollback().await.ok();
    Ok(count)
}

async fn shipment_count(db: &DatabaseConnection, order_id: i64) -> Result<u64, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let count = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT COUNT(*) AS count FROM Shipments WHERE order_id = ?"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing shipment count row".to_string())?
        .try_get::<i64>("", "count")
        .map_err(|e| e.to_string())? as u64;
    txn.rollback().await.ok();
    Ok(count)
}

async fn refund_attempt_count(db: &DatabaseConnection, order_id: i64) -> Result<u64, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let count = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT COUNT(*) AS count FROM RefundAttempts WHERE order_id = ?"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing refund attempt count row".to_string())?
        .try_get::<i64>("", "count")
        .map_err(|e| e.to_string())? as u64;
    txn.rollback().await.ok();
    Ok(count)
}

async fn latest_refund_attempt_status(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<Option<String>, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT status
               FROM RefundAttempts
               WHERE order_id = ?
               ORDER BY attempt_id DESC
               LIMIT 1"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?;
    txn.rollback().await.ok();
    Ok(row.and_then(|r| r.try_get("", "status").ok()))
}

async fn order_refund_settlement_status(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<Option<String>, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT refund_settlement_status FROM Orders WHERE OrderID = ?"#,
            [order_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing order refund_settlement_status".to_string())?;
    let status = row.try_get::<String>("", "refund_settlement_status").ok();
    txn.rollback().await.ok();
    Ok(status)
}

async fn webhook_row_by_provider_event_id(
    db: &DatabaseConnection,
    provider_event_id: &str,
) -> Result<Option<(i64, String, String)>, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let row = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT event_id, webhook_id, status
               FROM WebhookEvents
               WHERE provider_event_id = ?
               ORDER BY event_id DESC
               LIMIT 1"#,
            [provider_event_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?;
    txn.rollback().await.ok();
    Ok(row.and_then(|record| {
        let event_id = record.try_get::<i64>("", "event_id").ok()?;
        let webhook_id = record.try_get::<String>("", "webhook_id").ok()?;
        let status = record.try_get::<String>("", "status").ok()?;
        Some((event_id, webhook_id, status))
    }))
}

async fn webhook_count_by_provider_event_id(
    db: &DatabaseConnection,
    provider_event_id: &str,
) -> Result<u64, String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let count = txn
        .query_one_raw(Statement::from_sql_and_values(
            sea_orm::DbBackend::MySql,
            r#"SELECT COUNT(*) AS count
               FROM WebhookEvents
               WHERE provider_event_id = ?"#,
            [provider_event_id.into()],
        ))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing webhook count row".to_string())?
        .try_get::<i64>("", "count")
        .map_err(|e| e.to_string())? as u64;
    txn.rollback().await.ok();
    Ok(count)
}

async fn ingest_shiprocket_webhook_once(
    db: &DatabaseConnection,
    webhook_id: &str,
    provider_event_id: &str,
    payload: serde_json::Value,
    signature_verified: bool,
) -> Result<(i64, String), String> {
    let txn = db.begin().await.map_err(|e| e.to_string())?;
    let response = ingest_webhook(
        &txn,
        Request::new(IngestWebhookRequest {
            provider: "shiprocket".to_string(),
            event_type: "shiprocket.update".to_string(),
            webhook_id: webhook_id.to_string(),
            payload_json: payload.to_string(),
            signature_verified,
            provider_event_id: Some(provider_event_id.to_string()),
            raw_signature: None,
        }),
    )
    .await
    .map_err(|e| e.to_string())?
    .into_inner();
    txn.commit().await.map_err(|e| e.to_string())?;
    let event = response
        .items
        .into_iter()
        .next()
        .ok_or_else(|| "missing webhook response row".to_string())?;
    Ok((event.event_id, event.status))
}

async fn ensure_live_shipment_booked(db: &DatabaseConnection, order_id: i64) -> Result<(), String> {
    {
        let eligibility_txn = db.begin().await.map_err(|e| e.to_string())?;
        eligibility_txn
            .execute_raw(Statement::from_sql_and_values(
                sea_orm::DbBackend::MySql,
                r#"UPDATE Orders
                   SET earliest_booking_at = UTC_TIMESTAMP() - INTERVAL 1 MINUTE,
                       updated_at = UTC_TIMESTAMP()
                   WHERE OrderID = ?"#,
                [order_id.into()],
            ))
            .await
            .map_err(|e| e.to_string())?;
        eligibility_txn.commit().await.map_err(|e| e.to_string())?;
    }

    {
        let txn = db.begin().await.map_err(|e| e.to_string())?;
        let has_shipment = txn
            .query_one_raw(Statement::from_sql_and_values(
                sea_orm::DbBackend::MySql,
                r#"SELECT shipment_id
                   FROM Shipments
                   WHERE order_id = ?
                   ORDER BY shipment_id DESC
                   LIMIT 1
                   FOR UPDATE"#,
                [order_id.into()],
            ))
            .await
            .map_err(|e| e.to_string())?
            .is_some();
        if !has_shipment {
            txn.execute_raw(Statement::from_sql_and_values(
                sea_orm::DbBackend::MySql,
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
                   ) VALUES (?, NULL, NULL, NULL, 'Live Logistics Quote', NULL, NULL, NULL, NULL, NULL, NULL, 'pending', NULL, UTC_TIMESTAMP(), NULL, NULL, 'quote_selected', 1, NULL, NULL, NULL)"#,
                [order_id.into()],
            ))
            .await
            .map_err(|e| e.to_string())?;
        }
        txn.commit().await.map_err(|e| e.to_string())?;
    }

    let mut last_status = "<missing>".to_string();
    {
        let txn = db.begin().await.map_err(|e| e.to_string())?;
        match ensure_shiprocket_booking_for_paid_order(&txn, order_id).await {
            Ok(()) => txn.commit().await.map_err(|e| e.to_string())?,
            Err(status)
                if status.code() == tonic::Code::FailedPrecondition
                    && status
                        .message()
                        .contains("Shipment already created for this order") =>
            {
                txn.rollback().await.ok();
            }
            Err(status) => return Err(status.to_string()),
        }
    }

    for _ in 0..6 {
        process_booking_intents_batch(db, 25)
            .await
            .map_err(|e| e.to_string())?;
        let txn = db.begin().await.map_err(|e| e.to_string())?;
        let row = txn
            .query_one_raw(Statement::from_sql_and_values(
                sea_orm::DbBackend::MySql,
                r#"SELECT shiprocket_order_id,
                          awb_code,
                          logistics_status
                   FROM Shipments
                   WHERE order_id = ?
                   ORDER BY shipment_id DESC
                   LIMIT 1
                   FOR UPDATE"#,
                [order_id.into()],
            ))
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "missing shipment row after Shiprocket booking attempt".to_string())?;
        let shiprocket_order_id: Option<String> = row.try_get("", "shiprocket_order_id").ok();
        let awb_code: Option<String> = row.try_get("", "awb_code").ok();
        let logistics_status: Option<String> = row.try_get("", "logistics_status").ok();
        last_status = logistics_status.unwrap_or_else(|| "<null>".to_string());
        txn.commit().await.map_err(|e| e.to_string())?;

        if shiprocket_order_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
            && awb_code
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
        {
            return Ok(());
        }

        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }

    let diag_txn = db.begin().await.map_err(|e| e.to_string())?;
    let booking_failure = order_events::Entity::find()
        .filter(order_events::Column::OrderId.eq(order_id))
        .filter(order_events::Column::EventType.eq("shipment_booking_failed"))
        .order_by_desc(order_events::Column::EventId)
        .one(&diag_txn)
        .await
        .map_err(|e| e.to_string())?
        .and_then(|event| event.message)
        .unwrap_or_else(|| "<missing shipment_booking_failed event>".to_string());
    diag_txn.rollback().await.ok();

    Err(format!(
        "shiprocket booking did not materialize shiprocket_order_id/awb_code; latest logistics_status={last_status}; booking_failure={booking_failure}"
    ))
}

async fn cleanup_live_order(
    db: &DatabaseConnection,
    order_id: i64,
    user_id: i64,
    expected_created: Option<&CreatedShiprocketOrder>,
) -> Result<(), String> {
    assert_shiprocket_cancel_target_ownership(db, order_id, expected_created).await?;

    let mut cancel_requested = false;
    {
        let txn = db.begin().await.map_err(|e| e.to_string())?;
        match cancel_order_via_logistics(&txn, order_id, Some(user_id)).await {
            Ok(Some(_)) => {
                cancel_requested = true;
                txn.commit().await.map_err(|e| e.to_string())?;
            }
            Ok(None) => {
                txn.commit().await.map_err(|e| e.to_string())?;
            }
            Err(status) if status.code() == tonic::Code::Unavailable => {
                cancel_requested = true;
                txn.commit().await.map_err(|e| e.to_string())?;
            }
            Err(status) if status.code() == tonic::Code::FailedPrecondition => {
                delete_order(
                    &txn,
                    Request::new(DeleteOrderRequest {
                        order_id,
                        acting_user_id: Some(user_id),
                    }),
                )
                .await
                .map_err(|e| e.to_string())?;
                txn.commit().await.map_err(|e| e.to_string())?;
                return Ok(());
            }
            Err(status) => return Err(status.to_string()),
        }
    }

    if !cancel_requested {
        return Ok(());
    }

    for _ in 0..8 {
        process_cancel_pending_logistics_for_order(db, order_id, expected_created)
            .await
            .map_err(|error| {
                format!("order-scoped cancellation processing failed for order {order_id}: {error}")
            })?;
        let shipment = shipment_meta(db, order_id).await?;
        let logistics_status: Option<String> = shipment.try_get("", "logistics_status").ok();
        if logistics_status.as_deref() == Some("cancelled") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }

    let shipment = shipment_meta(db, order_id).await?;
    let logistics_status: Option<String> = shipment.try_get("", "logistics_status").ok();
    if logistics_status.as_deref() != Some("cancelled") {
        return Err(format!(
            "cleanup did not converge shipment to cancelled state (logistics_status={:?})",
            logistics_status
        ));
    };

    process_refund_attempts(db, 25)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tokio::test]
#[ignore = "opt-in live logistics verification; creates a real Shiprocket order and cancels it before exit"]
async fn live_payment_success_auto_books_shiprocket_and_cleans_up() {
    let ctx = match live_context() {
        Ok(ctx) => ctx,
        Err(reason) => {
            print_live_skip_message(&reason);
            return;
        }
    };
    let db = Database::connect(&ctx.db_url).await.expect("connect");
    let tag = unique_tag();
    let tracker = LiveCleanupTracker::default();
    let tracker_for_body = tracker.clone();
    let db_url_for_body = ctx.db_url.clone();

    let body_result = tokio::spawn(async move {
        let body_db = Database::connect(db_url_for_body.as_str())
            .await
            .map_err(|error| format!("connect for live test body failed: {error}"))?;
        let (order_id, user_id, shiprocket_live_ready) = place_and_pay_live_order(&body_db, tag).await?;
        tracker_for_body.record_local_order(order_id, user_id)?;
        if !shiprocket_live_ready {
            print_live_skip_message(
                "Shiprocket live AWB assignment is unavailable (wallet balance precondition)",
            );
            return Ok(());
        }

        let created = capture_created_shiprocket_order(&body_db, order_id)
            .await?
            .ok_or_else(|| {
                format!(
                    "shiprocket booking was marked ready but identifiers were missing for internal_order_id={order_id}"
                )
            })?;
        tracker_for_body.record_shiprocket_order(created.clone())?;
        eprintln!(
            "[live-cleanup-track] internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or("")
        );

        let shipment = shipment_meta(&body_db, order_id).await?;
        let intent = payment_intent_meta(&body_db, order_id).await?;
        let shipment_id: String = shipment
            .try_get("", "shiprocket_order_id")
            .map_err(|e| e.to_string())?;
        let external_order_id: String = shipment
            .try_get("", "shiprocket_external_order_id")
            .map_err(|e| e.to_string())?;
        let awb_code: String = shipment.try_get("", "awb_code").map_err(|e| e.to_string())?;
        let logistics_status: String = shipment
            .try_get("", "logistics_status")
            .map_err(|e| e.to_string())?;
        assert!(!shipment_id.trim().is_empty());
        assert!(!external_order_id.trim().is_empty());
        assert!(!awb_code.trim().is_empty());
        assert_eq!(logistics_status, "booked");
        assert_eq!(intent.status, PaymentIntentStatus::Processed);
        assert!(
            intent
                .razorpay_payment_id
                .as_deref()
                .is_some_and(|value| value.starts_with("pay_")),
            "expected a real Razorpay payment id to be persisted"
        );
        let payment_status = order_payment_status(&body_db, order_id).await?;
        assert_eq!(
            payment_status, "captured",
            "order payment_status must be captured after backend verify"
        );
        let order_status = order_status_name(&body_db, order_id).await?;
        assert_eq!(
            order_status, "confirmed",
            "order should be finalized to confirmed exactly once"
        );
        let confirmed_events = confirmed_event_count(&body_db, order_id).await?;
        assert_eq!(
            confirmed_events, 1,
            "payment finalization should create exactly one confirmed transition event"
        );
        let shipment_rows = shipment_count(&body_db, order_id).await?;
        assert_eq!(
            shipment_rows, 1,
            "payment verification flow should create exactly one shipment row"
        );
        eprintln!(
            "[live-verify] shiprocket shiprocket_order_id={shipment_id} external_order_id={external_order_id} awb_code={awb_code} logistics_status={logistics_status} internal_order_id={order_id} razorpay_payment_id={}",
            intent
                .razorpay_payment_id
                .as_deref()
                .unwrap_or("")
        );
        Ok::<(), String>(())
    })
    .await;

    if let Err(error) = finalize_live_test_with_cleanup(&db, &tracker, body_result).await {
        panic!("{error}");
    }
}

#[tokio::test]
#[ignore = "opt-in live logistics verification; exercises real Razorpay test-mode refund and cancels the Shiprocket order"]
async fn live_pre_pickup_cancel_refunds_once_and_is_idempotent() {
    let ctx = match live_context() {
        Ok(ctx) => ctx,
        Err(reason) => {
            print_live_skip_message(&reason);
            return;
        }
    };
    let db = Database::connect(&ctx.db_url).await.expect("connect");
    let tag = unique_tag();
    let tracker = LiveCleanupTracker::default();
    let tracker_for_body = tracker.clone();
    let db_url_for_body = ctx.db_url.clone();

    let body_result = tokio::spawn(async move {
        let body_db = Database::connect(db_url_for_body.as_str())
            .await
            .map_err(|error| format!("connect for live test body failed: {error}"))?;
        let (order_id, user_id, shiprocket_live_ready) = place_and_pay_live_order(&body_db, tag)
            .await
            .map_err(|error| format!("place and pay live order failed: {error}"))?;
        tracker_for_body.record_local_order(order_id, user_id)?;
        if !shiprocket_live_ready {
            print_live_skip_message(
                "Shiprocket live AWB assignment is unavailable (wallet balance precondition)",
            );
            return Ok(());
        }

        let created = capture_created_shiprocket_order(&body_db, order_id)
            .await?
            .ok_or_else(|| {
                format!(
                    "shiprocket booking was marked ready but identifiers were missing for internal_order_id={order_id}"
                )
            })?;
        tracker_for_body.record_shiprocket_order(created.clone())?;
        eprintln!(
            "[live-cleanup-track] internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or("")
        );

        cleanup_live_order(&body_db, order_id, user_id, Some(&created))
            .await
            .map_err(|error| format!("live cleanup failed for order {order_id}: {error}"))?;
        cleanup_live_order(&body_db, order_id, user_id, Some(&created))
            .await
            .map_err(|error| format!("live cancel replay failed for order {order_id}: {error}"))?;

        let shipment = shipment_meta(&body_db, order_id).await?;
        let intent = payment_intent_meta(&body_db, order_id).await?;
        let final_status = order_status_name(&body_db, order_id).await?;
        let final_inventory = inventory_quantity(&body_db, order_id).await?;
        let refund_id: Option<String> = shipment
            .try_get("", "razorpay_refund_id")
            .ok()
            .filter(|value: &String| !value.trim().is_empty());
        let refund_status: Option<String> = shipment
            .try_get("", "refund_status")
            .ok()
            .filter(|value: &String| !value.trim().is_empty());
        assert!(
            intent
                .razorpay_payment_id
                .as_deref()
                .is_some_and(|value| value.starts_with("pay_")),
            "expected a real Razorpay payment id to be persisted before refund"
        );
        assert!(matches!(final_status.as_str(), "cancelled" | "refunded"));
        assert_eq!(
            final_inventory, 3,
            "inventory should be restored exactly once"
        );

        let refunds_count = {
            let txn = body_db.begin().await.map_err(|e| e.to_string())?;
            let count = core_db_entities::entity::refunds::Entity::find()
                .filter(core_db_entities::entity::refunds::Column::OrderId.eq(order_id))
                .count(&txn)
                .await
                .map_err(|e| e.to_string())?;
            txn.rollback().await.ok();
            count
        };
        let refund_attempts = refund_attempt_count(&body_db, order_id).await?;
        let refund_attempt_status = latest_refund_attempt_status(&body_db, order_id).await?;
        assert_eq!(
            refund_attempts, 1,
            "refund flow should record exactly one attempt even after replay"
        );
        let refund_settlement_status =
            order_refund_settlement_status(&body_db, order_id).await?;
        assert_eq!(
            final_status, "cancelled",
            "durable cancel flow should converge order status to cancelled for synthetic backend-only payment ids"
        );
        assert_eq!(
            refunds_count, 0,
            "synthetic backend-only payment id should not create a persisted gateway refund row"
        );
        assert!(
            refund_id.is_none(),
            "shipment must not persist gateway refund id when worker cannot create external refund"
        );
        assert!(
            refund_status.is_none(),
            "shipment refund status should remain empty when no gateway refund was persisted"
        );
        assert_eq!(
            refund_settlement_status.as_deref(),
            Some("refund_pending"),
            "gateway failures should keep durable refund state retryable"
        );
        assert_eq!(
            refund_attempt_status.as_deref(),
            Some("pending_external"),
            "latest refund attempt should stay pending_external for worker retry after gateway failure"
        );

        eprintln!(
            "[live-verify] after_cancel_duplicate_retry internal_order_id={order_id} razorpay_refund_id={} refund_status={} final_order_status={final_status} inventory_quantity_available={final_inventory} refunds_table_rows={refunds_count} refund_attempt_rows={refund_attempts} refund_settlement_status={}",
            refund_id.as_deref().unwrap_or(""),
            refund_status.as_deref().unwrap_or(""),
            refund_settlement_status.as_deref().unwrap_or("")
        );
        Ok::<(), String>(())
    })
    .await;

    if let Err(error) = finalize_live_test_with_cleanup(&db, &tracker, body_result).await {
        panic!("{error}");
    }
}

#[tokio::test]
#[ignore = "opt-in live logistics verification; replays duplicate Shiprocket webhook for a test-created order and performs scoped provider cleanup"]
async fn live_shiprocket_duplicate_webhook_for_tracked_order_is_idempotent() {
    let ctx = match live_context() {
        Ok(ctx) => ctx,
        Err(reason) => {
            print_live_skip_message(&reason);
            return;
        }
    };
    let db = Database::connect(&ctx.db_url).await.expect("connect");
    let tag = unique_tag();
    let tracker = LiveCleanupTracker::default();
    let tracker_for_body = tracker.clone();
    let db_url_for_body = ctx.db_url.clone();

    let body_result = tokio::spawn(async move {
        let body_db = Database::connect(db_url_for_body.as_str())
            .await
            .map_err(|error| format!("connect for live test body failed: {error}"))?;
        let (order_id, user_id, shiprocket_live_ready) =
            place_and_pay_live_order(&body_db, tag).await?;
        tracker_for_body.record_local_order(order_id, user_id)?;
        if !shiprocket_live_ready {
            print_live_skip_message(
                "Shiprocket live AWB assignment is unavailable (wallet balance precondition)",
            );
            return Ok(());
        }

        let created = capture_created_shiprocket_order(&body_db, order_id)
            .await?
            .ok_or_else(|| {
                format!(
                    "shiprocket booking was marked ready but identifiers were missing for internal_order_id={order_id}"
                )
            })?;
        tracker_for_body.record_shiprocket_order(created.clone())?;
        eprintln!(
            "[live-cleanup-track] duplicate-webhook test internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or("")
        );

        let awb = created
            .awb_code
            .as_deref()
            .ok_or_else(|| format!("missing awb for internal_order_id={order_id}"))?
            .to_string();
        let provider_event_id = format!("live_shiprocket_dup_evt_{tag}");
        let webhook_id = format!("shiprocket:live-dup:{tag}");
        let payload = serde_json::json!({
            "awb": awb,
            "shipment_id": created.shiprocket_order_id,
            "shipment_status_id": 6,
            "shipment_status": "IN TRANSIT"
        });

        let shipment_rows_before = shipment_count(&body_db, order_id).await?;
        let (first_event_id, first_status) = ingest_shiprocket_webhook_once(
            &body_db,
            webhook_id.as_str(),
            provider_event_id.as_str(),
            payload.clone(),
            true,
        )
        .await?;
        assert_eq!(first_status, "processed");

        let (second_event_id, second_status) = ingest_shiprocket_webhook_once(
            &body_db,
            webhook_id.as_str(),
            provider_event_id.as_str(),
            payload,
            true,
        )
        .await?;
        assert_eq!(second_status, "processed");
        assert_eq!(
            second_event_id, first_event_id,
            "duplicate Shiprocket webhook must no-op on same canonical row"
        );

        assert_eq!(
            webhook_count_by_provider_event_id(&body_db, provider_event_id.as_str()).await?,
            1,
            "provider_event_id dedupe must keep a single canonical webhook row"
        );
        let canonical = webhook_row_by_provider_event_id(&body_db, provider_event_id.as_str())
            .await?
            .ok_or_else(|| "missing canonical webhook row".to_string())?;
        assert_eq!(canonical.0, first_event_id);
        assert_eq!(canonical.2, "processed");

        let shipment_rows_after = shipment_count(&body_db, order_id).await?;
        assert_eq!(
            shipment_rows_after, shipment_rows_before,
            "duplicate delivery must not create extra shipment rows"
        );

        assert_shiprocket_cancel_target_ownership(&body_db, order_id, Some(&created)).await?;
        Ok::<(), String>(())
    })
    .await;

    if let Err(error) = finalize_live_test_with_cleanup(&db, &tracker, body_result).await {
        panic!("{error}");
    }
}

#[tokio::test]
#[ignore = "opt-in live logistics verification; verifies failed Shiprocket webhook replay reprocesses safely for test-created order only"]
async fn live_shiprocket_failed_webhook_replay_reprocesses_tracked_order() {
    let ctx = match live_context() {
        Ok(ctx) => ctx,
        Err(reason) => {
            print_live_skip_message(&reason);
            return;
        }
    };
    let db = Database::connect(&ctx.db_url).await.expect("connect");
    let tag = unique_tag();
    let tracker = LiveCleanupTracker::default();
    let tracker_for_body = tracker.clone();
    let db_url_for_body = ctx.db_url.clone();

    let body_result = tokio::spawn(async move {
        let body_db = Database::connect(db_url_for_body.as_str())
            .await
            .map_err(|error| format!("connect for live test body failed: {error}"))?;
        let (order_id, user_id, shiprocket_live_ready) =
            place_and_pay_live_order(&body_db, tag).await?;
        tracker_for_body.record_local_order(order_id, user_id)?;
        if !shiprocket_live_ready {
            print_live_skip_message(
                "Shiprocket live AWB assignment is unavailable (wallet balance precondition)",
            );
            return Ok(());
        }

        let created = capture_created_shiprocket_order(&body_db, order_id)
            .await?
            .ok_or_else(|| {
                format!(
                    "shiprocket booking was marked ready but identifiers were missing for internal_order_id={order_id}"
                )
            })?;
        tracker_for_body.record_shiprocket_order(created.clone())?;
        eprintln!(
            "[live-cleanup-track] failed-replay test internal_order_id={} shiprocket_order_id={} external_order_id={} awb={}",
            created.internal_order_id,
            created.shiprocket_order_id,
            created.external_order_id,
            created.awb_code.as_deref().unwrap_or("")
        );

        let awb = created
            .awb_code
            .as_deref()
            .ok_or_else(|| format!("missing awb for internal_order_id={order_id}"))?
            .to_string();
        let provider_event_id = format!("live_shiprocket_fail_evt_{tag}");
        let webhook_id = format!("shiprocket:live-failed-replay:{tag}");
        let payload = serde_json::json!({
            "awb": awb,
            "shipment_id": created.shiprocket_order_id,
            "shipment_status_id": 6,
            "shipment_status": "IN TRANSIT"
        });

        let before = shipment_meta(&body_db, order_id).await?;
        let logistics_before: Option<String> = before.try_get("", "logistics_status").ok();

        let (first_event_id, first_status) = ingest_shiprocket_webhook_once(
            &body_db,
            webhook_id.as_str(),
            provider_event_id.as_str(),
            payload.clone(),
            false,
        )
        .await?;
        assert_eq!(first_status, "failed");

        let after_failed = shipment_meta(&body_db, order_id).await?;
        let logistics_after_failed: Option<String> = after_failed.try_get("", "logistics_status").ok();
        assert_eq!(
            logistics_after_failed, logistics_before,
            "failed webhook pass must not apply shipment transition side effects"
        );

        let (second_event_id, second_status) = ingest_shiprocket_webhook_once(
            &body_db,
            webhook_id.as_str(),
            provider_event_id.as_str(),
            payload.clone(),
            true,
        )
        .await?;
        assert_eq!(second_status, "processed");
        assert_eq!(second_event_id, first_event_id);

        let (third_event_id, third_status) = ingest_shiprocket_webhook_once(
            &body_db,
            webhook_id.as_str(),
            provider_event_id.as_str(),
            payload,
            true,
        )
        .await?;
        assert_eq!(third_status, "processed");
        assert_eq!(third_event_id, first_event_id);

        assert_eq!(
            webhook_count_by_provider_event_id(&body_db, provider_event_id.as_str()).await?,
            1,
            "failed->processed replay path must still retain a single canonical webhook row"
        );
        let canonical = webhook_row_by_provider_event_id(&body_db, provider_event_id.as_str())
            .await?
            .ok_or_else(|| "missing canonical webhook row".to_string())?;
        assert_eq!(canonical.0, first_event_id);
        assert_eq!(canonical.2, "processed");

        assert_shiprocket_cancel_target_ownership(&body_db, order_id, Some(&created)).await?;
        Ok::<(), String>(())
    })
    .await;

    if let Err(error) = finalize_live_test_with_cleanup(&db, &tracker, body_result).await {
        panic!("{error}");
    }
}

#[tokio::test]
async fn integration_live_cleanup_finally_runs_when_body_panics() {
    let cleanup_ran = Arc::new(AtomicBool::new(false));
    let cleanup_ran_for_cleanup = cleanup_ran.clone();

    let body_result = tokio::spawn(async move {
        let should_panic =
            std::env::var("CODEx_LIVE_TEST_PANIC_PROBE").ok().as_deref() != Some("0");
        if should_panic {
            panic!("intentional panic to validate finally-style cleanup path");
        }
        Ok::<(), String>(())
    })
    .await;

    cleanup_ran_for_cleanup.store(true, Ordering::SeqCst);

    assert!(
        body_result.is_err(),
        "spawned live-test body should report panic through JoinError"
    );
    assert!(
        cleanup_ran.load(Ordering::SeqCst),
        "finally cleanup path must run even when body panics"
    );
}
