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
    let token = bearer_token(&client, &cfg).await?;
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
    let res = client
        .get(&url)
        .header("Authorization", format!("Bearer {token}"))
        .query(&params)
        .send()
        .await?;
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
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

/// Load order + address + user + lines, create Shiprocket order, assign AWB, return tracking fields.
pub async fn book_shipment_for_order<C>(
    db: &C,
    order_id: i64,
) -> Result<ShiprocketBooking, ShiprocketError>
where
    C: ConnectionTrait,
{
    book_shipment_for_order_with_preferred_courier(db, order_id, None).await
}

pub async fn book_shipment_for_order_with_preferred_courier<C>(
    db: &C,
    order_id: i64,
    preferred_courier_id: Option<i64>,
) -> Result<ShiprocketBooking, ShiprocketError>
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
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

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

    let body = json!({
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
    });

    let token = bearer_token(&client, &cfg).await?;
    let create_url = format!("{}/orders/create/adhoc", cfg.api_base);
    let create_res = client
        .post(&create_url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;
    let create_status = create_res.status();
    let create_text = create_res.text().await.unwrap_or_default();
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
    let selected_courier_id = if let Some(cid) = preferred_courier_id {
        Some(cid)
    } else if let Some(cid) = cfg.courier_id {
        Some(cid)
    } else {
        let delivery_pin = address.postal_code.trim().to_string();
        let order_value_minor = order.grand_total_minor;
        match best_courier_quote_for_checkout(&delivery_pin, order_value_minor, total_units).await {
            Ok(Some(q)) => Some(q.courier_id),
            Ok(None) => None,
            Err(e) => {
                warn!(
                    "shiprocket quote unavailable during AWB assign fallback: {}",
                    e
                );
                None
            }
        }
    };
    if let Some(cid) = selected_courier_id {
        assign_map.insert("courier_id".to_string(), json!(cid));
    }
    let assign_body = Value::Object(assign_map);

    let assign_url = format!("{}/courier/assign/awb", cfg.api_base);
    let assign_res = client
        .post(&assign_url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&assign_body)
        .send()
        .await?;
    let assign_status = assign_res.status();
    let assign_text = assign_res.text().await.unwrap_or_default();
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
    token: &str,
) -> Result<PickupWarehouseAddress, ShiprocketError> {
    let url = format!("{}/settings/company/pickup", cfg.api_base);
    let res = client
        .get(&url)
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await?;
    let status = res.status();
    let text = res.text().await.unwrap_or_default();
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
/// pickup location, mirroring `book_shipment_for_order_with_preferred_courier`'s create+assign-AWB
/// shape but with pickup/shipping sides swapped (the customer is now the pickup point).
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
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;
    let token = bearer_token(&client, &cfg).await?;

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

    let warehouse = fetch_primary_pickup_address(&client, &cfg, &token).await?;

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
    let create_res = client
        .post(&create_url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await?;
    let create_status = create_res.status();
    let create_text = create_res.text().await.unwrap_or_default();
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
    let assign_res = client
        .post(&assign_url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&assign_body)
        .send()
        .await?;
    let assign_status = assign_res.status();
    let assign_text = assign_res.text().await.unwrap_or_default();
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

pub async fn schedule_pickup_for_shipment(
    shiprocket_shipment_id: &str,
    pickup_at: chrono::DateTime<chrono::Utc>,
) -> Result<(), ShiprocketError> {
    let shipment_id = shiprocket_shipment_id.trim().parse::<i64>().map_err(|_| {
        ShiprocketError::CreateOrderFailed("invalid shiprocket shipment id".to_string())
    })?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;
    let token = bearer_token(&client, &cfg).await?;
    let url = format!("{}/courier/generate/pickup", cfg.api_base);
    let res = client
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&json!({
            "shipment_id": [shipment_id],
            "pickup_date": pickup_at.format("%Y-%m-%d").to_string(),
        }))
        .send()
        .await?;
    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        // Shiprocket returns 400 when pickup is already queued (idempotent retry / dashboard).
        if status == reqwest::StatusCode::BAD_REQUEST
            && text.to_lowercase().contains("already in pickup queue")
        {
            return Ok(());
        }
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "pickup scheduling failed HTTP {status}: {text}"
        )));
    }
    Ok(())
}

pub async fn cancel_shiprocket_order(shiprocket_order_id: &str) -> Result<(), ShiprocketError> {
    let order_id = shiprocket_order_id.trim().parse::<i64>().map_err(|_| {
        ShiprocketError::CreateOrderFailed("invalid shiprocket order id".to_string())
    })?;
    let cfg = Config::from_env().ok_or(ShiprocketError::NotConfigured)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;
    let token = bearer_token(&client, &cfg).await?;
    let url = format!("{}/orders/cancel", cfg.api_base);
    let res = client
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .json(&json!({ "ids": [order_id] }))
        .send()
        .await?;
    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(ShiprocketError::CreateOrderFailed(format!(
            "cancel order failed HTTP {status}: {text}"
        )));
    }
    Ok(())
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
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;
    let token = bearer_token(&client, &cfg).await?;
    let url = format!(
        "{}/courier/track/awb/{}",
        cfg.api_base,
        awb.replace(' ', "")
    );
    let res = client
        .get(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send()
        .await?;
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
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
    use super::parse_track_api_response;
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
