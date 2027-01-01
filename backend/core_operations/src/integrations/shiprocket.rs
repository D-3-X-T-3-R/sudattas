//! Shiprocket REST API: auth, quote, create adhoc order, assign AWB, pickup scheduling,
//! and cancellation.

use crate::load_env_once;
use core_db_entities::entity::{
    exchange_requests, order_details, orders, shipping_addresses, users,
};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::warn;

use super::shiprocket_status::{parse_shiprocket_status_id, shiprocket_status_label_for_id};

const DEFAULT_API_BASE: &str = "https://apiv2.shiprocket.in/v1/external";
const TOKEN_TTL: Duration = Duration::from_secs(200 * 3600);
/// From Shiprocket's list of order statuses, which is not the list of shipment statuses.
const ORDER_STATUS_CANCELLED: i64 = 5;
/// From the list of shipment statuses.
const AWB_ASSIGNED: i32 = 1;

#[derive(Debug, Error)]
pub enum ShiprocketError {
    #[error("Shiprocket is not configured (set SHIPROCKET_EMAIL and SHIPROCKET_PASSWORD)")]
    NotConfigured,
    #[error("order {0} not found")]
    OrderNotFound(i64),
    #[error("shipping address for order {0} not found")]
    AddressNotFound(i64),
    #[error("user {0} not found for order")]
    UserNotFound(i64),
    #[error("order {0} has no line items")]
    NoLineItems(i64),
    #[error("exchange request {0} not found")]
    ExchangeNotFound(i64),
    #[error("exchange {0}'s order item no longer exists")]
    ExchangeOrderDetailNotFound(i64),
    #[error(
        "no pickup location matching the saved pickup location found on this Shiprocket account"
    )]
    PickupLocationNotFound,
    #[error("order {0} is missing PublicOrderRef (database migration required)")]
    MissingPublicOrderRef(i64),
    #[error(
        "customer phone is required for Shiprocket; no valid phone on shipping address or user {0}"
    )]
    MissingPhone(i64),
    #[error("Shiprocket auth failed: {0}")]
    AuthFailed(String),
    #[error("Shiprocket create order failed: {0}")]
    CreateOrderFailed(String),
    #[error("Shiprocket assign AWB failed: {0}")]
    AssignAwbFailed(String),
    #[error("Shiprocket tracking fetch failed: {0}")]
    TrackFailed(String),
    #[error("Shiprocket lookup failed: {0}")]
    LookupFailed(String),
    #[error("Shiprocket pickup request failed: {0}")]
    PickupFailed(String),
    #[error("Shiprocket quote fetch failed: {0}")]
    QuoteFailed(String),
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("database error: {0}")]
    Db(#[from] sea_orm::DbErr),
}

#[derive(Clone)]
struct Config {
    email: String,
    password: String,
    api_base: String,
    pickup_location: String,
    pickup_postcode: Option<String>,
    default_weight_kg: f64,
    estimated_unit_weight_kg: f64,
    length_cm: f64,
    breadth_cm: f64,
    height_cm: f64,
    courier_id: Option<i64>,
}

impl Config {
    fn from_env() -> Option<Self> {
        let prefix = "SHIPROCKET";
        load_env_once();
        let email = std::env::var(format!("{prefix}_EMAIL"))
            .ok()?
            .trim()
            .to_string();
        let password = std::env::var(format!("{prefix}_PASSWORD"))
            .ok()?
            .trim()
            .to_string();
        if email.is_empty() || password.is_empty() {
            return None;
        }
        let api_base = std::env::var(format!("{prefix}_API_BASE"))
            .unwrap_or_else(|_| DEFAULT_API_BASE.to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();
        let settings = crate::business_settings::current();
        let pickup_location = settings.pickup_location;
        let pickup_postcode =
            (!settings.pickup_postcode.is_empty()).then_some(settings.pickup_postcode);
        let default_weight_kg = settings.default_weight_kg;
        let estimated_unit_weight_kg = std::env::var(format!("{prefix}_ESTIMATED_UNIT_WEIGHT_KG"))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(default_weight_kg);
        let length_cm = settings.package_length_cm;
        let breadth_cm = settings.package_breadth_cm;
        let height_cm = settings.package_height_cm;
        let courier_id = settings.courier_id;
        Some(Self {
            email,
            password,
            api_base,
            pickup_location,
            pickup_postcode,
            default_weight_kg,
            estimated_unit_weight_kg,
            length_cm,
            breadth_cm,
            height_cm,
            courier_id,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ShiprocketBooking {
    pub awb_code: String,
    pub courier_name: String,
    pub shiprocket_order_id: Option<String>,
    /// Shiprocket shipment id (string) — stored in `Shipments.shiprocket_order_id`.
    pub shiprocket_shipment_id: String,
    pub shiprocket_status_id: Option<i32>,
    pub shiprocket_status_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ShiprocketCourierQuote {
    pub courier_id: i64,
    pub courier_name: String,
    /// Shipping charge in paise (minor units).
    pub shipping_amount_minor: i64,
    pub estimated_delivery_days: Option<i32>,
}

#[derive(Deserialize)]
struct LoginResponse {
    token: String,
}

static TOKEN_CACHE: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn cached_token() -> Option<String> {
    let guard = TOKEN_CACHE.lock().ok()?;
    let (tok, at) = guard.as_ref()?;
    if at.elapsed() < TOKEN_TTL {
        Some(tok.clone())
    } else {
        None
    }
}

/// Drops the saved token, unless another request already replaced it.
fn forget_token(rejected: &str) {
    if let Ok(mut guard) = TOKEN_CACHE.lock() {
        if guard.as_ref().is_some_and(|(token, _)| token == rejected) {
            *guard = None;
        }
    }
}

fn set_cached_token(token: String) {
    if let Ok(mut g) = TOKEN_CACHE.lock() {
        *g = Some((token, Instant::now()));
    }
}

async fn login(client: &reqwest::Client, cfg: &Config) -> Result<String, ShiprocketError> {
    let url = format!("{}/auth/login", cfg.api_base);
    let res = client
        .post(&url)
        .json(&json!({ "email": cfg.email, "password": cfg.password }))
        .send()
        .await?;
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(ShiprocketError::AuthFailed(format!(
            "HTTP {status}: {body}"
        )));
    }
    let parsed: LoginResponse = serde_json::from_str(&body)
        .map_err(|_| ShiprocketError::AuthFailed(format!("invalid login JSON: {body}")))?;
    Ok(parsed.token)
}

async fn bearer_token(client: &reqwest::Client, cfg: &Config) -> Result<String, ShiprocketError> {
    if let Some(t) = cached_token() {
        return Ok(t);
    }
    let t = login(client, cfg).await?;
    set_cached_token(t.clone());
    Ok(t)
}

fn first_shipment_id(v: &Value) -> Option<i64> {
    v.get("payload")
        .and_then(|p| p.get("shipment_id"))
        .and_then(|x| x.as_i64())
        .or_else(|| v.get("shipment_id").and_then(|x| x.as_i64()))
        .or_else(|| {
            v.get("payload")
                .and_then(|p| p.get("shipment_id"))
                .and_then(|x| x.as_str())
                .and_then(|s| s.parse().ok())
        })
}

fn first_order_id(v: &Value) -> Option<String> {
    v.pointer("/payload/order_id")
        .and_then(|x| x.as_i64())
        .map(|x| x.to_string())
        .or_else(|| {
            v.pointer("/payload/order_id")
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            v.get("order_id")
                .and_then(|x| x.as_i64())
                .map(|x| x.to_string())
        })
        .or_else(|| {
            v.get("order_id")
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
}

fn extract_assign_shipment_status(v: &Value) -> (Option<i32>, Option<String>) {
    let id = v
        .pointer("/response/data/shipment_status_id")
        .and_then(|x| x.as_i64())
        .or_else(|| {
            v.pointer("/payload/shipment_status_id")
                .and_then(|x| x.as_i64())
        })
        .or_else(|| v.get("shipment_status_id").and_then(|x| x.as_i64()))
        .or_else(|| {
            v.get("data")
                .and_then(|d| d.get("shipment_status_id"))
                .and_then(|x| x.as_i64())
        })
        .map(|x| x as i32);
    let label = v
        .pointer("/response/data/shipment_status")
        .and_then(|x| x.as_str())
        .or_else(|| {
            v.pointer("/payload/shipment_status")
                .and_then(|x| x.as_str())
        })
        .or_else(|| v.get("shipment_status").and_then(|x| x.as_str()))
        .map(std::string::ToString::to_string);
    (id, label)
}

fn first_awb_and_courier(v: &Value) -> Option<(String, String)> {
    let awb = v
        .get("awb_code")
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .or_else(|| {
            v.get("response")
                .and_then(|r| r.get("data"))
                .and_then(|d| d.get("awb_code"))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            v.get("payload")
                .and_then(|p| p.get("awb_code"))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        });
    let courier = v
        .get("courier_name")
        .and_then(|x| x.as_str())
        .map(str::to_string)
        .or_else(|| {
            v.get("response")
                .and_then(|r| r.get("data"))
                .and_then(|d| d.get("courier_name"))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
        .or_else(|| {
            v.get("payload")
                .and_then(|p| p.get("courier_name"))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        });
    match (awb, courier) {
        (Some(a), Some(c)) => Some((a, c)),
        (Some(a), None) => Some((a, "Courier".to_string())),
        _ => None,
    }
}

fn parse_i64_like(v: Option<&Value>) -> Option<i64> {
    let v = v?;
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|x| i64::try_from(x).ok()))
        .or_else(|| v.as_f64().map(|x| x.round() as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn parse_f64_like(v: Option<&Value>) -> Option<f64> {
    let v = v?;
    v.as_f64()
        .or_else(|| v.as_i64().map(|x| x as f64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn rupees_to_minor(rupees: f64) -> i64 {
    (rupees * 100.0).round() as i64
}

fn parse_etd_days(v: Option<&Value>) -> Option<i32> {
    let raw = v?.as_str()?.trim();
    if raw.is_empty() {
        return None;
    }
    let mut num = String::new();
    for c in raw.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else if !num.is_empty() {
            break;
        }
    }
    num.parse::<i32>().ok()
}

fn extract_courier_rows(v: &Value) -> Vec<Value> {
    let candidates = [
        "/data/available_courier_companies",
        "/available_courier_companies",
        "/response/data/available_courier_companies",
        "/data/courier_data/available_courier_companies",
    ];
    for p in candidates {
        if let Some(arr) = v.pointer(p).and_then(|x| x.as_array()) {
            return arr.clone();
        }
    }
    Vec::new()
}

fn parse_quote_row(row: &Value) -> Option<ShiprocketCourierQuote> {
    let courier_id = parse_i64_like(
        row.get("courier_company_id")
            .or_else(|| row.get("courier_id"))
            .or_else(|| row.get("id")),
    )?;
    let courier_name = row
        .get("courier_name")
        .or_else(|| row.get("courier_company_name"))
        .or_else(|| row.get("name"))
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Courier")
        .to_string();

    let freight_rupees = parse_f64_like(
        row.get("freight_charge")
            .or_else(|| row.get("rate"))
            .or_else(|| row.get("courier_charge"))
            .or_else(|| row.get("total_charge")),
    )?;
    let cod_rupees = parse_f64_like(row.get("cod_charges")).unwrap_or(0.0);
    let shipping_amount_minor = rupees_to_minor(freight_rupees + cod_rupees);
    if shipping_amount_minor < 0 {
        return None;
    }

    let estimated_delivery_days = parse_i64_like(row.get("estimated_delivery_days"))
        .and_then(|d| i32::try_from(d).ok())
        .or_else(|| parse_etd_days(row.get("etd")));

    Some(ShiprocketCourierQuote {
        courier_id,
        courier_name,
        shipping_amount_minor,
        estimated_delivery_days,
    })
}

fn estimate_checkout_weight_kg(cfg: &Config, total_units: i64) -> f64 {
    let units = total_units.max(1) as f64;
    let unit_based = cfg.estimated_unit_weight_kg.max(0.05) * units;
    unit_based.max(cfg.default_weight_kg.max(0.05))
}

pub async fn best_courier_quote_for_checkout(
    delivery_postcode: &str,
    order_value_minor: i64,
    total_units: i64,
) -> Result<Option<ShiprocketCourierQuote>, ShiprocketError> {
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let pickup_postcode = cfg.pickup_postcode.as_deref().ok_or_else(|| {
        ShiprocketError::QuoteFailed("set the pickup postcode in Admin Settings".to_string())
    })?;
    let pickup: String = pickup_postcode
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let delivery: String = delivery_postcode
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if pickup.len() < 6 || delivery.len() < 6 {
        return Err(ShiprocketError::QuoteFailed(
            "pickup/delivery postcode must have at least 6 digits".to_string(),
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let weight_kg = estimate_checkout_weight_kg(&cfg, total_units);
    let declared_value_rupees = (order_value_minor.max(0) as f64) / 100.0;
    let url = format!("{}/courier/serviceability/", cfg.api_base);
    let params: Vec<(&str, String)> = vec![
        ("pickup_postcode", pickup),
        ("delivery_postcode", delivery),
        ("weight", format!("{weight_kg:.3}")),
        ("cod", "0".to_string()),
        ("declared_value", format!("{declared_value_rupees:.2}")),
    ];
    let (status, body) = call(&client, &cfg, |c| c.get(&url).query(&params)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::QuoteFailed(format!(
            "HTTP {status}: {body}"
        )));
    }
    let v: Value =
        serde_json::from_str(&body).map_err(|_| ShiprocketError::QuoteFailed(body.clone()))?;
    let mut quotes: Vec<ShiprocketCourierQuote> = extract_courier_rows(&v)
        .iter()
        .filter_map(parse_quote_row)
        .collect();
    if quotes.is_empty() {
        return Ok(None);
    }
    quotes.sort_by_key(|q| {
        (
            q.shipping_amount_minor,
            q.estimated_delivery_days.unwrap_or(999),
            q.courier_id,
        )
    });
    Ok(quotes.into_iter().next())
}

/// The order as `/orders/create/adhoc` and `/orders/update/adhoc` want it, with its active items.
async fn forward_order_body<C>(
    db: &C,
    cfg: &Config,
    order_id: i64,
) -> Result<Value, ShiprocketError>
where
    C: ConnectionTrait,
{
    let order = orders::Entity::find_by_id(order_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::OrderNotFound(order_id))?;

    let address = shipping_addresses::Entity::find_by_id(order.shipping_address_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::AddressNotFound(order_id))?;
    let user = users::Entity::find_by_id(order.user_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::UserNotFound(order.user_id))?;

    let address_phone = address.phone_number.as_deref().unwrap_or("").trim();
    let user_phone = user.phone.as_deref().unwrap_or("").trim();
    let source_phone = if !address_phone.is_empty() {
        address_phone
    } else {
        user_phone
    };
    let phone_digits: String = source_phone
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if phone_digits.len() < 10 {
        return Err(ShiprocketError::MissingPhone(order.user_id));
    }
    // Shiprocket create-order API expects a 10-digit mobile number for billing_phone.
    let phone = if phone_digits.len() > 10 {
        phone_digits[phone_digits.len() - 10..].to_string()
    } else {
        phone_digits
    };

    let lines = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order_id))
        .filter(order_details::Column::ItemStatus.eq("active"))
        .all(db)
        .await?;
    if lines.is_empty() {
        return Err(ShiprocketError::NoLineItems(order_id));
    }

    let name_full = address
        .recipient_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            user.full_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(user.username.as_str());
    let (billing_first, billing_last) = split_name(name_full);
    let billing_last = if billing_last.trim().is_empty() {
        "NA".to_string()
    } else {
        billing_last
    };

    let addr_line1 = [
        address.apartment_no_or_name.as_deref(),
        address.road.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    let addr_line1 = if addr_line1.is_empty() {
        address.city.clone()
    } else {
        addr_line1
    };

    let order_ref = order.public_order_ref.trim();
    if order_ref.is_empty() {
        return Err(ShiprocketError::MissingPublicOrderRef(order_id));
    }
    let order_ref = order_ref.to_string();

    let order_date = order.order_date.format("%Y-%m-%d %H:%M").to_string();

    let order_items: Vec<Value> = lines
        .iter()
        .map(|l| {
            let name = l.title.as_deref().unwrap_or("Item").to_string();
            let sku = crate::product_sku::public_reference(
                l.sku.as_deref(),
                &format!("OD-{}", l.order_detail_id),
            );
            let units = l.quantity.max(1);
            let rupees = (l.unit_price_minor as f64) / 100.0;
            json!({
                "name": name,
                "sku": sku,
                "units": units,
                "selling_price": format!("{:.2}", rupees),
            })
        })
        .collect();

    let active_items_minor: i64 = lines
        .iter()
        .map(|l| {
            if l.line_total_minor > 0 {
                l.line_total_minor
            } else {
                i64::from(l.unit_price_minor) * l.quantity.max(0)
            }
        })
        .sum();
    let sub_total_rupees = (active_items_minor.max(0) as f64) / 100.0;
    let total_units: i64 = lines.iter().map(|l| l.quantity.max(1)).sum();
    let booking_weight_kg = cfg.default_weight_kg.max(0.05) * (total_units.max(1) as f64);
    let payment_method = if order
        .payment_method
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("cod"))
    {
        "COD"
    } else {
        "Prepaid"
    };

    Ok(json!({
        "order_id": order_ref,
        "order_date": order_date,
        "pickup_location": cfg.pickup_location,
        "billing_customer_name": billing_first,
        "billing_last_name": billing_last,
        "billing_address": addr_line1,
        "billing_address_2": "",
        "billing_city": address.city,
        "billing_pincode": address.postal_code.trim(),
        "billing_state": address.state_region,
        "billing_country": address.country,
        "billing_email": user.email,
        "billing_phone": phone,
        "shipping_is_billing": true,
        "order_items": order_items,
        "payment_method": payment_method,
        "sub_total": format!("{:.2}", sub_total_rupees),
        "length": cfg.length_cm,
        "breadth": cfg.breadth_cm,
        "height": cfg.height_cm,
        "weight": booking_weight_kg,
    }))
}

fn api_client() -> Result<reqwest::Client, ShiprocketError> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?)
}

/// Sends one signed-in request and returns its HTTP status and body. If Shiprocket does not accept
/// the saved token, signs in again and sends the request once more.
async fn call(
    client: &reqwest::Client,
    cfg: &Config,
    request: impl Fn(&reqwest::Client) -> reqwest::RequestBuilder,
) -> Result<(reqwest::StatusCode, String), ShiprocketError> {
    let token = bearer_token(client, cfg).await?;
    let mut res = request(client).bearer_auth(&token).send().await?;
    if matches!(
        res.status(),
        reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
    ) {
        warn!(status = %res.status(), "Shiprocket refused the saved token; signing in again");
        forget_token(&token);
        let token = bearer_token(client, cfg).await?;
        res = request(client).bearer_auth(token).send().await?;
    }
    let status = res.status();
    Ok((status, res.text().await?))
}

/// Shiprocket's numbers for an order of ours.
#[derive(Debug, Clone)]
pub struct ShiprocketOrderRef {
    pub shipment_id: String,
    pub order_id: Option<String>,
}

/// Creates the order at Shiprocket, without a courier. Our order reference makes this safe to
/// repeat: Shiprocket then returns the order it already has, unchanged.
pub async fn create_shiprocket_order<C>(
    db: &C,
    order_id: i64,
) -> Result<ShiprocketOrderRef, ShiprocketError>
where
    C: ConnectionTrait,
{
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let body = forward_order_body(db, &cfg, order_id).await?;
    let url = format!("{}/orders/create/adhoc", cfg.api_base);
    let (status, text) = call(&api_client()?, &cfg, |c| c.post(&url).json(&body)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "HTTP {status}: {text}"
        )));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|_| ShiprocketError::CreateOrderFailed(format!("invalid JSON: {text}")))?;
    if parse_i64_like(v.get("status_code")) == Some(ORDER_STATUS_CANCELLED) {
        return Err(ShiprocketError::CreateOrderFailed(
            "this order is already cancelled at Shiprocket, so it cannot be booked again"
                .to_string(),
        ));
    }
    let shipment_id = first_shipment_id(&v).ok_or_else(|| {
        ShiprocketError::CreateOrderFailed(format!("missing shipment_id in response: {text}"))
    })?;
    Ok(ShiprocketOrderRef {
        shipment_id: shipment_id.to_string(),
        order_id: first_order_id(&v),
    })
}

/// Sends the items and amount again after some were cancelled. Only works before a tracking
/// number is assigned.
pub async fn update_shiprocket_order<C>(db: &C, order_id: i64) -> Result<(), ShiprocketError>
where
    C: ConnectionTrait,
{
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let body = forward_order_body(db, &cfg, order_id).await?;
    let url = format!("{}/orders/update/adhoc", cfg.api_base);
    let (status, text) = call(&api_client()?, &cfg, |c| c.post(&url).json(&body)).await?;
    let updated = serde_json::from_str::<Value>(&text)
        .is_ok_and(|v| v.get("success").and_then(Value::as_bool) == Some(true));
    if !status.is_success() || !updated {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "updating the items failed HTTP {status}: {text}"
        )));
    }
    Ok(())
}

async fn show_shipment(shipment_id: &str) -> Result<Value, ShiprocketError> {
    let id = shipment_id.trim().parse::<i64>().map_err(|_| {
        ShiprocketError::LookupFailed(format!("invalid shipment id {shipment_id:?}"))
    })?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let url = format!("{}/shipments/{id}", cfg.api_base);
    let (status, text) = call(&api_client()?, &cfg, |c| c.get(&url)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::LookupFailed(format!(
            "shipment {id}: HTTP {status}: {text}"
        )));
    }
    serde_json::from_str(&text)
        .map_err(|_| ShiprocketError::LookupFailed(format!("invalid JSON: {text}")))
}

/// The Shiprocket order a shipment belongs to, if the shipment still has our tracking number.
pub async fn find_order_of_shipment(
    shipment_id: &str,
    awb: Option<&str>,
) -> Result<Option<String>, ShiprocketError> {
    let v = show_shipment(shipment_id).await?;
    let theirs = v
        .pointer("/data/awb")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if !theirs.eq_ignore_ascii_case(awb.unwrap_or_default()) {
        return Ok(None);
    }
    Ok(parse_i64_like(v.pointer("/data/order_id")).map(|id| id.to_string()))
}

/// The tracking number Shiprocket already gave this shipment, if any.
pub async fn find_assigned_awb(
    order: &ShiprocketOrderRef,
) -> Result<Option<ShiprocketBooking>, ShiprocketError> {
    let v = show_shipment(&order.shipment_id).await?;
    let field = |path: &str| {
        v.pointer(path)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    Ok(field("/data/awb").map(|awb_code| ShiprocketBooking {
        awb_code,
        courier_name: field("/data/courier").unwrap_or_else(|| "Courier".to_string()),
        shiprocket_order_id: order.order_id.clone(),
        shiprocket_shipment_id: order.shipment_id.clone(),
        shiprocket_status_id: Some(AWB_ASSIGNED),
        shiprocket_status_label: Some(shiprocket_status_label_for_id(AWB_ASSIGNED)),
    }))
}

/// Books the courier for an order that exists at Shiprocket.
pub async fn assign_awb<C>(
    db: &C,
    order_id: i64,
    shiprocket_order: &ShiprocketOrderRef,
    preferred_courier_id: Option<i64>,
) -> Result<ShiprocketBooking, ShiprocketError>
where
    C: ConnectionTrait,
{
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let shipment_id = shiprocket_order.shipment_id.trim();
    let shipment_id = shipment_id.parse::<i64>().map_err(|_| {
        ShiprocketError::AssignAwbFailed(format!("invalid shipment id {shipment_id:?}"))
    })?;
    let mut body = json!({ "shipment_id": shipment_id, "is_return": 0 });
    let courier_id = match preferred_courier_id.or(cfg.courier_id) {
        Some(id) => Some(id),
        None => cheapest_courier_for_order(db, order_id).await?,
    };
    if let Some(id) = courier_id {
        body["courier_id"] = json!(id);
    }
    let url = format!("{}/courier/assign/awb", cfg.api_base);
    let (status, text) = call(&api_client()?, &cfg, |c| c.post(&url).json(&body)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::AssignAwbFailed(format!(
            "HTTP {status}: {text}"
        )));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|_| ShiprocketError::AssignAwbFailed(format!("invalid JSON: {text}")))?;
    // A refusal also answers HTTP 200.
    if parse_i64_like(v.get("awb_assign_status")) == Some(0) {
        return Err(ShiprocketError::AssignAwbFailed(format!("refused: {text}")));
    }
    let (awb_code, courier_name) = first_awb_and_courier(&v).ok_or_else(|| {
        ShiprocketError::AssignAwbFailed(format!("missing awb in response: {text}"))
    })?;
    let (status_id, status_label) = extract_assign_shipment_status(&v);
    let status_id = status_id.unwrap_or(AWB_ASSIGNED);
    Ok(ShiprocketBooking {
        awb_code,
        courier_name,
        shiprocket_order_id: shiprocket_order.order_id.clone(),
        shiprocket_shipment_id: shiprocket_order.shipment_id.clone(),
        shiprocket_status_id: Some(status_id),
        shiprocket_status_label: status_label
            .or_else(|| Some(shiprocket_status_label_for_id(status_id))),
    })
}

/// None lets Shiprocket choose.
async fn cheapest_courier_for_order<C>(
    db: &C,
    order_id: i64,
) -> Result<Option<i64>, ShiprocketError>
where
    C: ConnectionTrait,
{
    let order = orders::Entity::find_by_id(order_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::OrderNotFound(order_id))?;
    let address = shipping_addresses::Entity::find_by_id(order.shipping_address_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::AddressNotFound(order_id))?;
    let units: i64 = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order_id))
        .filter(order_details::Column::ItemStatus.eq("active"))
        .all(db)
        .await?
        .iter()
        .map(|l| l.quantity.max(1))
        .sum();
    let postcode = address.postal_code.trim();
    match best_courier_quote_for_checkout(postcode, order.grand_total_minor, units).await {
        Ok(quote) => Ok(quote.map(|q| q.courier_id)),
        Err(error) => {
            warn!(order_id, error = %error, "no courier quote; Shiprocket will choose the courier");
            Ok(None)
        }
    }
}

/// Warehouse address as registered on the Shiprocket dashboard for `cfg.pickup_location` —
/// fetched live rather than duplicated into env vars, so it can never drift out of sync with
/// whatever's actually configured there.
struct PickupWarehouseAddress {
    name: String,
    address: String,
    address_2: String,
    city: String,
    state: String,
    country: String,
    pincode: String,
    phone: String,
    email: String,
}

async fn fetch_primary_pickup_address(
    client: &reqwest::Client,
    cfg: &Config,
) -> Result<PickupWarehouseAddress, ShiprocketError> {
    let url = format!("{}/settings/company/pickup", cfg.api_base);
    let (status, text) = call(client, cfg, |c| c.get(&url)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "fetching pickup locations failed HTTP {status}: {text}"
        )));
    }
    let json: Value = serde_json::from_str(&text)
        .map_err(|_| ShiprocketError::CreateOrderFailed(format!("invalid JSON: {text}")))?;
    let addresses = json["data"]["shipping_address"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let matched = addresses
        .iter()
        .find(|a| a["pickup_location"].as_str().unwrap_or("").trim() == cfg.pickup_location.trim())
        .ok_or(ShiprocketError::PickupLocationNotFound)?;

    let as_str = |key: &str| matched[key].as_str().unwrap_or("").trim().to_string();
    Ok(PickupWarehouseAddress {
        name: as_str("name"),
        address: as_str("address"),
        address_2: as_str("address_2"),
        city: as_str("city"),
        state: as_str("state"),
        country: as_str("country"),
        pincode: as_str("pin_code"),
        phone: as_str("phone"),
        email: as_str("email"),
    })
}

/// Books the reverse-pickup leg of an exchange: a Shiprocket "return order" that has the courier
/// collect the original item from the customer and deliver it to the registered warehouse
/// pickup location, like a normal booking
/// but with pickup/shipping sides swapped (the customer is now the pickup point).
/// Does NOT call `schedule_pickup_for_shipment` — that's a separate, explicit step so booking
/// this doesn't itself dispatch a real courier visit.
pub async fn create_reverse_pickup_for_exchange<C>(
    db: &C,
    exchange_id: i64,
) -> Result<ShiprocketBooking, ShiprocketError>
where
    C: ConnectionTrait,
{
    let exchange = exchange_requests::Entity::find_by_id(exchange_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::ExchangeNotFound(exchange_id))?;

    let order = orders::Entity::find_by_id(exchange.order_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::OrderNotFound(exchange.order_id))?;

    let address = shipping_addresses::Entity::find_by_id(order.shipping_address_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::AddressNotFound(exchange.order_id))?;

    let user = users::Entity::find_by_id(exchange.user_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::UserNotFound(exchange.user_id))?;

    let detail = order_details::Entity::find_by_id(exchange.order_detail_id)
        .one(db)
        .await?
        .ok_or(ShiprocketError::ExchangeOrderDetailNotFound(exchange_id))?;

    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let client = api_client()?;

    let address_phone = address.phone_number.as_deref().unwrap_or("").trim();
    let user_phone = user.phone.as_deref().unwrap_or("").trim();
    let source_phone = if !address_phone.is_empty() {
        address_phone
    } else {
        user_phone
    };
    let phone_digits: String = source_phone
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if phone_digits.len() < 10 {
        return Err(ShiprocketError::MissingPhone(exchange.user_id));
    }
    let customer_phone = if phone_digits.len() > 10 {
        phone_digits[phone_digits.len() - 10..].to_string()
    } else {
        phone_digits
    };

    let name_full = address
        .recipient_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            user.full_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or(user.username.as_str())
        .to_string();

    let addr_line1 = [
        address.apartment_no_or_name.as_deref(),
        address.road.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    let addr_line1 = if addr_line1.is_empty() {
        address.city.clone()
    } else {
        addr_line1
    };

    let warehouse = fetch_primary_pickup_address(&client, &cfg).await?;

    let order_ref = order.public_order_ref.trim();
    if order_ref.is_empty() {
        return Err(ShiprocketError::MissingPublicOrderRef(exchange.order_id));
    }
    // Shiprocket order ids must be unique across the account; the original order's ref is
    // already used by the forward shipment, so this leg gets its own derived reference.
    let return_order_ref = format!("{order_ref}-RTN{exchange_id}");
    let order_date = chrono::Utc::now().format("%Y-%m-%d %H:%M").to_string();

    let sku = crate::product_sku::public_reference(
        detail.sku.as_deref(),
        &format!("OD-{}", detail.order_detail_id),
    );
    let item_name = detail.title.as_deref().unwrap_or("Item").to_string();
    let qty = exchange.quantity.max(1);
    let unit_price_rupees = (detail.unit_price_minor as f64) / 100.0;
    let sub_total_rupees = unit_price_rupees * (qty as f64);

    let body = json!({
        "order_id": return_order_ref,
        "order_date": order_date,
        "pickup_customer_name": name_full,
        "pickup_last_name": "",
        "pickup_address": addr_line1,
        "pickup_address_2": "",
        "pickup_city": address.city,
        "pickup_pincode": address.postal_code.trim(),
        "pickup_state": address.state_region,
        "pickup_country": address.country,
        "pickup_email": user.email,
        "pickup_phone": customer_phone,
        "shipping_customer_name": warehouse.name,
        "shipping_address": warehouse.address,
        "shipping_address_2": warehouse.address_2,
        "shipping_city": warehouse.city,
        "shipping_pincode": warehouse.pincode,
        "shipping_state": warehouse.state,
        "shipping_country": warehouse.country,
        "shipping_email": warehouse.email,
        "shipping_phone": warehouse.phone,
        "order_items": [json!({
            "name": item_name,
            "sku": sku,
            "units": qty,
            "selling_price": format!("{:.2}", unit_price_rupees),
            "qc_enable": false,
        })],
        "payment_method": "Prepaid",
        "sub_total": format!("{:.2}", sub_total_rupees),
        "length": cfg.length_cm,
        "breadth": cfg.breadth_cm,
        "height": cfg.height_cm,
        "weight": cfg.default_weight_kg.max(0.05) * (qty as f64),
    });

    let create_url = format!("{}/orders/create/return", cfg.api_base);
    let (create_status, create_text) =
        call(&client, &cfg, |c| c.post(&create_url).json(&body)).await?;
    if !create_status.is_success() {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "HTTP {create_status}: {create_text}"
        )));
    }
    let create_json: Value = serde_json::from_str(&create_text)
        .map_err(|_| ShiprocketError::CreateOrderFailed(format!("invalid JSON: {create_text}")))?;

    let shipment_id = first_shipment_id(&create_json).ok_or_else(|| {
        ShiprocketError::CreateOrderFailed(format!(
            "missing shipment_id in response: {create_text}"
        ))
    })?;

    let mut assign_map = serde_json::Map::new();
    assign_map.insert("shipment_id".to_string(), json!(shipment_id));
    if let Some(cid) = cfg.courier_id {
        assign_map.insert("courier_id".to_string(), json!(cid));
    }
    let assign_body = Value::Object(assign_map);

    let assign_url = format!("{}/courier/assign/awb", cfg.api_base);
    let (assign_status, assign_text) =
        call(&client, &cfg, |c| c.post(&assign_url).json(&assign_body)).await?;
    if !assign_status.is_success() {
        return Err(ShiprocketError::AssignAwbFailed(format!(
            "HTTP {assign_status}: {assign_text}"
        )));
    }
    let assign_json: Value = serde_json::from_str(&assign_text)
        .map_err(|_| ShiprocketError::AssignAwbFailed(format!("invalid JSON: {assign_text}")))?;

    let (awb_code, courier_name) = first_awb_and_courier(&assign_json).ok_or_else(|| {
        ShiprocketError::AssignAwbFailed(format!("missing awb in response: {assign_text}"))
    })?;

    let (mut sr_id, mut sr_label) = extract_assign_shipment_status(&assign_json);
    if sr_id.is_none() {
        sr_id = Some(1);
    }
    if sr_label.is_none() {
        if let Some(id) = sr_id {
            sr_label = Some(shiprocket_status_label_for_id(id));
        }
    }

    Ok(ShiprocketBooking {
        awb_code,
        courier_name,
        shiprocket_order_id: first_order_id(&create_json),
        shiprocket_shipment_id: shipment_id.to_string(),
        shiprocket_status_id: sr_id,
        shiprocket_status_label: sr_label,
    })
}

/// Shiprocket books a pickup at most a week ahead, and refuses past dates.
const MAX_PICKUP_DAYS_AHEAD: i64 = 6;

/// HTTP 200 can still mean that no courier is coming.
fn pickup_was_accepted(body: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    if let Some(status) = v.get("pickup_status") {
        return parse_i64_like(Some(status)) == Some(1);
    }
    // A later date answers with `Status`, and a retry only says that it is in progress.
    v.get("Status").and_then(Value::as_bool) == Some(true)
        || v.get("message")
            .and_then(Value::as_str)
            .is_some_and(|m| m.to_lowercase().contains("pickup schedule in progress"))
}

/// Asks the courier to collect the parcel on that day, or on the nearest day Shiprocket accepts.
/// Returns the time it asked for.
pub async fn schedule_pickup_for_shipment(
    shiprocket_shipment_id: &str,
    pickup_at: chrono::DateTime<chrono::Utc>,
    retry: bool,
) -> Result<chrono::DateTime<chrono::Utc>, ShiprocketError> {
    let now = chrono::Utc::now();
    let pickup_at = pickup_at.clamp(now, now + chrono::Duration::days(MAX_PICKUP_DAYS_AHEAD));
    let day_in_india = (pickup_at + chrono::Duration::minutes(5 * 60 + 30)).format("%Y-%m-%d");
    let shipment_id = shiprocket_shipment_id.trim().parse::<i64>().map_err(|_| {
        ShiprocketError::CreateOrderFailed("invalid shiprocket shipment id".to_string())
    })?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let url = format!("{}/courier/generate/pickup", cfg.api_base);
    let mut body = json!({
        "shipment_id": [shipment_id],
        "pickup_date": [day_in_india.to_string()],
    });
    if retry {
        body["status"] = json!("retry");
    }
    let (status, text) = call(&api_client()?, &cfg, |c| c.post(&url).json(&body)).await?;
    // Shiprocket returns 400 when pickup is already queued (idempotent retry / dashboard).
    let already_queued = status == reqwest::StatusCode::BAD_REQUEST
        && text.to_lowercase().contains("already in pickup queue");
    if already_queued || (status.is_success() && pickup_was_accepted(&text)) {
        return Ok(pickup_at);
    }
    Err(ShiprocketError::PickupFailed(format!(
        "HTTP {status}: {text}"
    )))
}

pub async fn cancel_shiprocket_order(shiprocket_order_id: &str) -> Result<(), ShiprocketError> {
    let order_id = shiprocket_order_id.trim().parse::<i64>().map_err(|_| {
        ShiprocketError::CreateOrderFailed("invalid shiprocket order id".to_string())
    })?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let url = format!("{}/orders/cancel", cfg.api_base);
    let body = json!({ "ids": [order_id] });
    let (status, text) = call(&api_client()?, &cfg, |c| c.post(&url).json(&body)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "cancel order failed HTTP {status}: {text}"
        )));
    }
    Ok(())
}

/// Whether Shiprocket shows the order as cancelled. After a courier is assigned, a cancelled order
/// first reads "Cancellation Requested", and the parcel may still be moving.
pub async fn shiprocket_order_is_cancelled(
    shiprocket_order_id: &str,
) -> Result<bool, ShiprocketError> {
    let order_id = shiprocket_order_id
        .trim()
        .parse::<i64>()
        .map_err(|_| ShiprocketError::LookupFailed("invalid shiprocket order id".to_string()))?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let url = format!("{}/orders/show/{order_id}", cfg.api_base);
    let (status, text) = call(&api_client()?, &cfg, |c| c.get(&url)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::LookupFailed(format!(
            "order {order_id}: HTTP {status}: {text}"
        )));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|_| ShiprocketError::LookupFailed(format!("invalid JSON: {text}")))?;
    let code = parse_i64_like(v.pointer("/data/status_code")).ok_or_else(|| {
        ShiprocketError::LookupFailed(format!("order {order_id} came back without a status"))
    })?;
    Ok(code == ORDER_STATUS_CANCELLED)
}

/// Latest tracking snapshot from Shiprocket `GET /courier/track/awb/{awb}` (used for refresh + webhook fallback).
#[derive(Debug, Clone)]
pub struct ShiprocketTrackingSnapshot {
    pub status_id: Option<i32>,
    pub status_label: Option<String>,
    /// The scan history when the API returns it (stored as JSON timeline).
    pub scan_events: Option<Value>,
}

fn parse_track_api_response(v: &Value) -> ShiprocketTrackingSnapshot {
    let nothing = ShiprocketTrackingSnapshot {
        status_id: None,
        status_label: None,
        scan_events: None,
    };
    let Some(data) = v
        .get("tracking_data")
        .or_else(|| v.pointer("/data/tracking_data"))
    else {
        return nothing;
    };
    // 0 means the lookup found nothing, even though the request itself succeeded.
    if parse_shiprocket_status_id(data.get("track_status")) == Some(0) {
        return nothing;
    }
    let rows = |key: &str| {
        data.get(key)
            .filter(|x| x.as_array().is_some_and(|rows| !rows.is_empty()))
    };
    ShiprocketTrackingSnapshot {
        // Despite its name, `shipment_status` is the number.
        status_id: parse_shiprocket_status_id(data.get("shipment_status")),
        status_label: rows("shipment_track")
            .and_then(|track| track[0].get("current_status"))
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from),
        scan_events: rows("shipment_track_activities").cloned(),
    }
}

/// Poll Shiprocket for the latest status for an AWB (configure webhooks for push updates in production).
pub async fn track_shipment_by_awb(
    awb: &str,
) -> Result<ShiprocketTrackingSnapshot, ShiprocketError> {
    let awb = awb.trim();
    if awb.is_empty() {
        return Err(ShiprocketError::TrackFailed("empty awb".to_string()));
    }
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let url = format!(
        "{}/courier/track/awb/{}",
        cfg.api_base,
        awb.replace(' ', "")
    );
    let (status, body) = call(&api_client()?, &cfg, |c| c.get(&url)).await?;
    if !status.is_success() {
        return Err(ShiprocketError::TrackFailed(format!(
            "HTTP {status}: {body}"
        )));
    }
    let v: Value =
        serde_json::from_str(&body).map_err(|_| ShiprocketError::TrackFailed(body.clone()))?;
    Ok(parse_track_api_response(&v))
}

fn split_name(full: &str) -> (String, String) {
    let parts: Vec<&str> = full.split_whitespace().collect();
    if parts.is_empty() {
        ("Customer".to_string(), String::new())
    } else if parts.len() == 1 {
        (parts[0].to_string(), String::new())
    } else {
        (parts[0].to_string(), parts[1..].join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_track_api_response, pickup_was_accepted};
    use serde_json::json;

    #[test]
    fn tracking_reads_the_documented_status_field() {
        for status in [json!(18), json!("18")] {
            let snap = parse_track_api_response(&json!({"tracking_data": {
                "track_status": 1, "shipment_status": status,
                "shipment_track": [{"current_status": "In Transit"}],
                "shipment_track_activities": [
                    {"date": "2027-01-01 10:00:00", "activity": "Hub", "sr-status": "18"}]
            }}));
            assert_eq!(snap.status_id, Some(18));
            assert_eq!(snap.status_label.as_deref(), Some("In Transit"));
            assert_eq!(snap.scan_events.unwrap()[0]["activity"], "Hub");
        }
    }

    #[test]
    fn only_a_booked_pickup_counts_as_accepted() {
        for body in [
            r#"{"pickup_status": 1, "response": {"status": 3}}"#,
            r#"{"Status": true, "Message": "Pickup scheduled", "Booked_date": "2027-01-05"}"#,
            r#"{"message": "Bulk Pickup Schedule in progress"}"#,
        ] {
            assert!(pickup_was_accepted(body), "{body}");
        }
        for body in [
            r#"{"pickup_status": 0, "response": {"data": "No courier"}}"#,
            r#"{"Status": false, "Message": "Cannot schedule"}"#,
            r#"{"message": "Something else"}"#,
            "{}",
            "<html>",
        ] {
            assert!(!pickup_was_accepted(body), "{body}");
        }
    }

    #[test]
    fn a_failed_lookup_has_no_status() {
        for data in [
            json!({"track_status": 0, "shipment_status": 7, "error": "no activities"}),
            json!({"track_status": 1, "shipment_status": ""}),
            json!({"track_status": 1, "shipment_status": "NA"}),
            json!({}),
        ] {
            let snap = parse_track_api_response(&json!({ "tracking_data": data }));
            assert_eq!(snap.status_id, None, "{data}");
        }
        assert_eq!(parse_track_api_response(&json!([])).status_id, None);
    }

    /// The number in the scan history is for that scan, and order numbers are another list.
    #[test]
    fn tracking_does_not_guess_from_other_fields() {
        let snap = parse_track_api_response(&json!({"tracking_data": {
            "track_status": 1, "current_status_id": 7,
            "shipment_track_activities": [{"sr-status": "7", "activity": "Delivered"}]
        }}));
        assert_eq!(snap.status_id, None);
    }
}
