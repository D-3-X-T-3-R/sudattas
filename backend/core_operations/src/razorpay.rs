//! Razorpay API client for server-authoritative order creation.
//! Requires RAZORPAY_KEY_ID and RAZORPAY_KEY_SECRET env vars (when not set, create_order returns Err).
//! Optional override: `RAZORPAY_API_BASE` (defaults to `https://api.razorpay.com/v1`).

use crate::load_env_once;
use reqwest::Client;
use serde::Deserialize;
use std::sync::OnceLock;
use std::time::Duration;
use tracing::{info, warn};

#[derive(Debug, Deserialize)]
pub struct PaymentEvidence {
    pub id: String,
    pub order_id: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
    pub captured: bool,
}

/// Read-only evidence lookup. Never infer capture from a browser signature.
pub async fn fetch_payment(payment_id: &str) -> Result<PaymentEvidence, String> {
    load_env_once();
    if !payment_id.starts_with("pay_")
        || !payment_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Invalid payment ID".into());
    }
    http_client()
        .get(format!("{}/{}", razorpay_payments_url(), payment_id))
        .basic_auth(
            std::env::var("RAZORPAY_KEY_ID").map_err(|_| "Missing provider key")?,
            Some(std::env::var("RAZORPAY_KEY_SECRET").map_err(|_| "Missing provider secret")?),
        )
        .send()
        .await
        .map_err(|_| "Payment lookup unavailable")?
        .error_for_status()
        .map_err(|_| "Payment lookup rejected")?
        .json()
        .await
        .map_err(|_| "Invalid payment evidence".into())
}

/// What the provider says about every payment attempted against one Razorpay order.
#[derive(Debug)]
pub enum OrderPaymentState {
    Captured(PaymentEvidence),
    /// Money is reserved at the bank but not captured yet.
    Authorized,
    Unpaid,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OrderPaymentLookupError {
    /// No provider credentials, so no payment can have been taken through them.
    NotConfigured,
    /// The provider does not recognise this order.
    UnknownOrder,
    /// Outage, timeout or refusal: the answer is unknown.
    Unavailable,
}

#[derive(Deserialize)]
struct OrderPayments {
    items: Vec<PaymentEvidence>,
}

/// Read-only: has anything been paid against this Razorpay order?
pub async fn fetch_order_payment_state(
    razorpay_order_id: &str,
) -> Result<OrderPaymentState, OrderPaymentLookupError> {
    load_env_once();
    if !razorpay_order_id.starts_with("order_")
        || !razorpay_order_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(OrderPaymentLookupError::UnknownOrder);
    }
    let (Ok(key), Ok(secret)) = (
        std::env::var("RAZORPAY_KEY_ID"),
        std::env::var("RAZORPAY_KEY_SECRET"),
    ) else {
        return Err(OrderPaymentLookupError::NotConfigured);
    };
    let response = http_client()
        .get(format!(
            "{}/{razorpay_order_id}/payments",
            razorpay_orders_url()
        ))
        .basic_auth(key, Some(secret))
        .send()
        .await
        .map_err(|_| OrderPaymentLookupError::Unavailable)?;
    if matches!(response.status().as_u16(), 400 | 404) {
        return Err(OrderPaymentLookupError::UnknownOrder);
    }
    let payments: OrderPayments = response
        .error_for_status()
        .map_err(|_| OrderPaymentLookupError::Unavailable)?
        .json()
        .await
        .map_err(|_| OrderPaymentLookupError::Unavailable)?;
    Ok(order_payment_state(payments.items, razorpay_order_id))
}

fn order_payment_state(items: Vec<PaymentEvidence>, razorpay_order_id: &str) -> OrderPaymentState {
    let mut authorized = false;
    for payment in items {
        if payment.order_id != razorpay_order_id {
            continue;
        }
        if payment.captured && payment.status == "captured" {
            return OrderPaymentState::Captured(payment);
        }
        authorized |= payment.status == "authorized";
    }
    if authorized {
        OrderPaymentState::Authorized
    } else {
        OrderPaymentState::Unpaid
    }
}

/// Shared HTTP client for all Razorpay calls. `reqwest`'s defaults have no timeout,
/// so a hung/slow Razorpay endpoint would otherwise block checkout/refund/verification
/// flows indefinitely.
fn http_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("failed to build Razorpay HTTP client")
    })
}

/// First characters of key id for logs (never log full key id or secret).
fn mask_razorpay_key_id(key_id: &str) -> String {
    let prefix: String = key_id.chars().take(14).collect();
    format!("{prefix}…")
}

fn razorpay_mode_label(key_id: &str) -> &'static str {
    if key_id.starts_with("rzp_live_") {
        "live"
    } else if key_id.starts_with("rzp_test_") {
        "test"
    } else {
        "unknown"
    }
}

fn razorpay_api_base() -> String {
    load_env_once();
    std::env::var("RAZORPAY_API_BASE")
        .unwrap_or_else(|_| "https://api.razorpay.com/v1".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn razorpay_orders_url() -> String {
    format!("{}/orders", razorpay_api_base())
}

fn razorpay_payments_url() -> String {
    format!("{}/payments", razorpay_api_base())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct RazorpayOrderResponse {
    id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct RazorpayRefundResponse {
    id: String,
    status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RazorpayRefundResult {
    pub refund_id: String,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RefundEvidence {
    pub id: String,
    pub payment_id: String,
    pub amount: i64,
    pub currency: String,
    pub status: String,
}

/// Why Razorpay did not return a refund.
#[derive(Debug)]
pub enum RefundError {
    /// No refund exists: Razorpay said no, or the request was never sent. Safe to send again.
    Refused(String),
    /// No clear answer, so the money may already be on its way. Look it up, never send it again.
    Unknown(String),
}

impl From<&str> for RefundError {
    /// Our own checks, made before anything is sent.
    fn from(reason: &str) -> Self {
        Self::Refused(reason.to_string())
    }
}

/// The note on every refund we create, so it can be found again if the answer is lost.
const REFUND_KEY_NOTE: &str = "refund_key";

/// Only Razorpay's own "bad request" answer is a refusal. A 409 means an earlier request may
/// still be running, and server errors say nothing about whether the refund was made.
fn refund_error(status: u16, body: &str) -> RefundError {
    let error = serde_json::from_str::<serde_json::Value>(body)
        .map(|v| v["error"].clone())
        .unwrap_or_default();
    if (400..500).contains(&status)
        && !matches!(status, 408 | 409 | 429)
        && error["code"] == "BAD_REQUEST_ERROR"
    {
        let reason = error["description"].as_str().unwrap_or("no reason given");
        RefundError::Refused(reason.chars().take(500).collect())
    } else {
        RefundError::Unknown(format!("Razorpay refund API error {status}: {body}"))
    }
}

/// Read-only: the refund we sent for this payment with this key, if Razorpay has it.
pub async fn find_refund(payment_id: &str, key: &str) -> Result<Option<RefundEvidence>, String> {
    #[derive(Deserialize)]
    struct Refunds {
        items: Vec<serde_json::Value>,
    }
    load_env_once();
    if !payment_id.starts_with("pay_")
        || !payment_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Invalid payment ID".into());
    }
    let refunds: Refunds = http_client()
        .get(format!(
            "{}/{payment_id}/refunds?count=100",
            razorpay_payments_url()
        ))
        .basic_auth(
            std::env::var("RAZORPAY_KEY_ID").map_err(|_| "Missing provider key")?,
            Some(std::env::var("RAZORPAY_KEY_SECRET").map_err(|_| "Missing provider secret")?),
        )
        .send()
        .await
        .map_err(|_| "Refund lookup unavailable")?
        .error_for_status()
        .map_err(|_| "Refund lookup rejected")?
        .json()
        .await
        .map_err(|_| "Invalid refund list")?;
    refunds
        .items
        .into_iter()
        .find(|refund| refund["notes"][REFUND_KEY_NOTE] == key)
        .map(|refund| serde_json::from_value(refund).map_err(|_| "Invalid refund evidence".into()))
        .transpose()
}

/// GET a known refund. Never substitute a new POST when its outcome is unknown.
pub async fn fetch_refund(id: &str) -> Result<RefundEvidence, String> {
    load_env_once();
    if !id.starts_with("rfnd_") || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Invalid refund ID".into());
    }
    http_client()
        .get(format!("{}/refunds/{id}", razorpay_api_base()))
        .basic_auth(
            std::env::var("RAZORPAY_KEY_ID").map_err(|_| "Missing provider key")?,
            Some(std::env::var("RAZORPAY_KEY_SECRET").map_err(|_| "Missing provider secret")?),
        )
        .send()
        .await
        .map_err(|_| "Refund lookup unavailable")?
        .error_for_status()
        .map_err(|_| "Refund lookup rejected")?
        .json()
        .await
        .map_err(|_| "Invalid refund evidence".into())
}

/// The smallest online payment Razorpay accepts.
pub const MIN_ORDER_PAISE: i64 = 100;

/// Why Razorpay has no order id for us. The details are for the log, not for customers.
#[derive(Debug)]
pub enum CreateOrderError {
    /// Nothing was created, so the same checkout can safely be tried again.
    NotCreated(String),
    /// The request may have gone through, for example after a timeout.
    Unknown(String),
}

impl std::fmt::Display for CreateOrderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotCreated(e) | Self::Unknown(e) => f.write_str(e),
        }
    }
}

/// Create a Razorpay order; returns the Razorpay order ID (e.g. "order_xxx").
/// Amount must be in paise (Razorpay minimum 100 for INR).
pub async fn create_order(
    amount_paise: i64,
    currency: &str,
    receipt: &str,
) -> Result<String, CreateOrderError> {
    use CreateOrderError::{NotCreated, Unknown};
    load_env_once();
    let setting = |key: &str| std::env::var(key).map_err(|_| NotCreated(format!("{key} not set")));
    let key_id = setting("RAZORPAY_KEY_ID")?;
    let key_secret = setting("RAZORPAY_KEY_SECRET")?;

    if amount_paise < MIN_ORDER_PAISE {
        return Err(NotCreated(
            "Razorpay minimum amount is 100 paise (INR 1.00)".to_string(),
        ));
    }

    let body = serde_json::json!({
        "amount": amount_paise,
        "currency": currency,
        "receipt": receipt,
    });

    let client = http_client();
    let res = client
        .post(razorpay_orders_url())
        .basic_auth(&key_id, Some(&key_secret))
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            let message = format!("Razorpay request failed: {e}");
            if e.is_connect() {
                NotCreated(message)
            } else {
                Unknown(message)
            }
        })?;

    let status = res.status();
    let text = res
        .text()
        .await
        .map_err(|e| Unknown(format!("Razorpay response read failed: {e}")))?;

    if !status.is_success() {
        let message = format!("Razorpay API error {status}: {text}");
        // 408 and 409 can be about a request that is still being handled.
        let refused = status.is_client_error() && !matches!(status.as_u16(), 408 | 409);
        return Err(if refused {
            NotCreated(message)
        } else {
            Unknown(message)
        });
    }

    let parsed: RazorpayOrderResponse = serde_json::from_str(&text)
        .map_err(|e| Unknown(format!("Razorpay response parse failed: {e}")))?;
    Ok(parsed.id)
}

/// Returns RAZORPAY_KEY_ID if set (for frontend Checkout; never expose secret).
pub fn key_id_for_frontend() -> Option<String> {
    load_env_once();
    std::env::var("RAZORPAY_KEY_ID").ok()
}

/// Create a Razorpay refund for a captured payment and return gateway refund details.
/// Amount is in paise.
pub async fn create_refund(
    payment_id: &str,
    amount_paise: i64,
    refund_idempotency_key: &str,
) -> Result<RazorpayRefundResult, RefundError> {
    load_env_once();
    let key_id = std::env::var("RAZORPAY_KEY_ID").map_err(|_| "RAZORPAY_KEY_ID not set")?;
    let key_secret =
        std::env::var("RAZORPAY_KEY_SECRET").map_err(|_| "RAZORPAY_KEY_SECRET not set")?;

    let pid = payment_id.trim();
    if pid.is_empty() {
        return Err("payment_id is required".into());
    }
    if amount_paise <= 0 {
        return Err("amount_paise must be positive".into());
    }
    let idem = refund_idempotency_key.trim();
    if idem.is_empty() {
        return Err("refund_idempotency_key is required".into());
    }
    if !idem
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            "refund_idempotency_key may only contain alphanumeric characters, underscores, and hyphens"
                .into(),
        );
    }

    let body = serde_json::json!({
        "amount": amount_paise,
        "notes": { REFUND_KEY_NOTE: idem }
    });

    let api_base = razorpay_api_base();
    let payments_collection_url = razorpay_payments_url();
    let url = format!("{}/{}/refund", payments_collection_url, pid);
    let body_for_log = serde_json::to_string(&body)
        .unwrap_or_else(|e| format!(r#"{{"error":"failed to serialize body for log: {e}"}}"#));
    info!(
        razorpay_refund_api_base = %api_base,
        razorpay_refund_payments_url = %payments_collection_url,
        razorpay_refund_post_url = %url,
        razorpay_refund_key_id_prefix = %mask_razorpay_key_id(&key_id),
        razorpay_refund_mode = %razorpay_mode_label(&key_id),
        razorpay_refund_request_body = %body_for_log,
        razorpay_refund_idempotency_key = %idem,
        razorpay_refund_payment_id = %pid,
        razorpay_refund_payment_id_len = pid.len(),
        razorpay_refund_payment_id_had_outer_whitespace = (pid != payment_id),
        "razorpay create_refund outbound request (diagnostic; secret not logged)"
    );

    let client = http_client();
    let res = client
        .post(&url)
        .basic_auth(&key_id, Some(&key_secret))
        .header("X-Refund-Idempotency", idem)
        .json(&body)
        .send()
        .await
        .map_err(|e| RefundError::Unknown(format!("Razorpay refund request failed: {e}")))?;

    let status = res.status();
    let text = res
        .text()
        .await
        .map_err(|e| RefundError::Unknown(format!("Razorpay refund response read failed: {e}")))?;

    if !status.is_success() {
        return Err(refund_error(status.as_u16(), &text));
    }

    let parsed: RazorpayRefundResponse = serde_json::from_str(&text)
        .map_err(|e| RefundError::Unknown(format!("Razorpay refund response parse failed: {e}")))?;
    Ok(RazorpayRefundResult {
        refund_id: parsed.id,
        status: parsed.status,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
struct RazorpayPaymentFetchResponse {
    amount: i64,
}

/// Fetch captured payment amount in paise from Razorpay (authoritative cap for refunds).
pub async fn fetch_payment_amount_paise(payment_id: &str) -> Result<i64, String> {
    load_env_once();
    let key_id = std::env::var("RAZORPAY_KEY_ID").map_err(|_| "RAZORPAY_KEY_ID not set")?;
    let key_secret =
        std::env::var("RAZORPAY_KEY_SECRET").map_err(|_| "RAZORPAY_KEY_SECRET not set")?;

    let pid = payment_id.trim();
    if pid.is_empty() {
        return Err("payment_id is required".to_string());
    }

    let url = format!("{}/{}", razorpay_payments_url(), pid);
    let client = http_client();

    // Bounded retry: this is a read-only GET, safe to retry on transient failure
    // (unlike create_order/create_refund, which must not be blindly retried).
    const MAX_ATTEMPTS: u32 = 3;
    let mut last_err = String::new();
    for attempt in 1..=MAX_ATTEMPTS {
        let outcome = async {
            let res = client
                .get(&url)
                .basic_auth(&key_id, Some(&key_secret))
                .send()
                .await
                .map_err(|e| format!("Razorpay payment fetch failed: {}", e))?;

            let status = res.status();
            let text = res
                .text()
                .await
                .map_err(|e| format!("Razorpay payment response read failed: {}", e))?;

            if !status.is_success() {
                return Err(format!("Razorpay payment API error {}: {}", status, text));
            }

            let parsed: RazorpayPaymentFetchResponse = serde_json::from_str(&text)
                .map_err(|e| format!("Razorpay payment response parse failed: {}", e))?;
            Ok(parsed.amount)
        }
        .await;

        match outcome {
            Ok(amount) => return Ok(amount),
            Err(e) => {
                warn!(attempt, MAX_ATTEMPTS, error = %e, "Razorpay payment fetch attempt failed");
                last_err = e;
                if attempt < MAX_ATTEMPTS {
                    tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt))).await;
                }
            }
        }
    }
    Err(last_err)
}
