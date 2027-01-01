//! What Razorpay really captured for a payment that was sent to review. Kept on the payment
//! intent (`metadata.captured`), so the money can be returned after the review.
use core_db_entities::entity::{orders, payment_intents};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapturedPayment {
    pub payment_id: String,
    pub amount: i64,
    pub currency: String,
}

impl std::fmt::Display for CapturedPayment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({}.{:02} {})",
            self.payment_id,
            self.amount / 100,
            self.amount % 100,
            self.currency
        )
    }
}

pub fn captured_payments(intent: &payment_intents::Model) -> Vec<CapturedPayment> {
    intent
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.get("captured"))
        .and_then(|found| serde_json::from_value(found.clone()).ok())
        .unwrap_or_default()
}

/// The intent's metadata with this payment added to it.
pub fn with_captured(intent: &payment_intents::Model, payment: CapturedPayment) -> Value {
    let mut found = captured_payments(intent);
    if !found.iter().any(|p| p.payment_id == payment.payment_id) {
        found.push(payment);
    }
    let mut metadata = match intent.metadata.clone() {
        Some(Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    metadata.insert("captured".to_string(), json!(found));
    Value::Object(metadata)
}

/// Why an admin must return this money in Razorpay, or `None` if the payment is exactly the one
/// the order asked for and can be refunded automatically.
pub fn refund_by_hand_reason(
    order: &orders::Model,
    intent: &payment_intents::Model,
) -> Option<String> {
    let found = captured_payments(intent);
    let expected = |p: &CapturedPayment| {
        Some(p.payment_id.as_str()) == intent.razorpay_payment_id.as_deref()
            && p.amount == order.grand_total_minor
            && Some(p.currency.as_str()) == order.currency.as_deref()
    };
    if found.len() <= 1 && found.iter().all(expected) {
        return None;
    }
    let list = found
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "Razorpay holds a payment that does not match this order: {list}. Refund it in the \
         Razorpay dashboard, then press Mark settled"
    ))
}
