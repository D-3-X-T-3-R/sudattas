//! Local stand-ins for Razorpay and Shiprocket, with the settings the tests assume.
//! Everything is set here explicitly, so nothing depends on `backend/.env` or a real provider.
#![allow(dead_code)]

use hmac::{Hmac, Mac};
use serde_json::json;
use sha2::Sha256;
use std::net::SocketAddr;
use std::sync::OnceLock;
use warp::Filter;

/// Orders from this amount ship free.
pub const FREE_SHIPPING_THRESHOLD_PAISE: i64 = 100_000;
/// What the stand-in courier charges for every other order.
pub const SHIPPING_RATE_PAISE: i64 = 4_900;
/// Shiprocket sends this value with each webhook.
pub const SHIPROCKET_WEBHOOK_TOKEN: &str = "itest-shiprocket-webhook-token";
const RAZORPAY_WEBHOOK_SECRET: &str = "itest-razorpay-webhook-secret";

/// Points the application at the stand-ins. Call it first in every test that places an order or
/// ingests a webhook: it also resets settings that an earlier test changed.
pub fn start() {
    static ADDRESS: OnceLock<SocketAddr> = OnceLock::new();
    let address = ADDRESS.get_or_init(serve);
    for (name, value) in [
        (
            "FREE_SHIPPING_THRESHOLD_MINOR",
            FREE_SHIPPING_THRESHOLD_PAISE.to_string(),
        ),
        ("RAZORPAY_API_BASE", format!("http://{address}/v1")),
        ("RAZORPAY_KEY_ID", "rzp_test_itest".to_string()),
        ("RAZORPAY_KEY_SECRET", "itest-razorpay-secret".to_string()),
        (
            "RAZORPAY_WEBHOOK_SECRET",
            RAZORPAY_WEBHOOK_SECRET.to_string(),
        ),
        (
            "SHIPROCKET_API_BASE",
            format!("http://{address}/v1/external"),
        ),
        ("SHIPROCKET_EMAIL", "fixture@example.invalid".to_string()),
        ("SHIPROCKET_PASSWORD", "fixture-only".to_string()),
        ("SHIPROCKET_PICKUP_LOCATION", "Fixture".to_string()),
        ("SHIPROCKET_PICKUP_POSTCODE", "560001".to_string()),
        (
            "SHIPROCKET_WEBHOOK_SECRET",
            SHIPROCKET_WEBHOOK_TOKEN.to_string(),
        ),
    ] {
        std::env::set_var(name, value);
    }
}

/// The signature Razorpay would send with this webhook body.
pub fn razorpay_webhook_signature(body: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(RAZORPAY_WEBHOOK_SECRET.as_bytes()).expect("hmac");
    mac.update(body.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Runs on its own thread, because each `#[tokio::test]` stops its runtime when it ends.
fn serve() -> SocketAddr {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("provider stand-in runtime");
        runtime.block_on(async move {
            let login = warp::path!("v1" / "external" / "auth" / "login")
                .and(warp::post())
                .map(|| warp::reply::json(&json!({ "token": "itest-token" })));
            let quote = warp::path!("v1" / "external" / "courier" / "serviceability")
                .and(warp::get())
                .map(|| {
                    warp::reply::json(&json!({ "data": { "available_courier_companies": [{
                        "courier_company_id": 777,
                        "courier_name": "Fixture",
                        "freight_charge": SHIPPING_RATE_PAISE / 100,
                        "etd": "3 days"
                    }] } }))
                });
            let create_order = warp::path!("v1" / "orders").and(warp::post()).map(|| {
                let id = format!("order_{}", uuid::Uuid::new_v4().simple());
                warp::reply::json(&json!({ "id": id }))
            });
            let order_payments = warp::path!("v1" / "orders" / String / "payments")
                .and(warp::get())
                .map(|_order: String| {
                    warp::reply::json(&json!({ "entity": "collection", "items": [] }))
                });
            let refund = warp::path!("v1" / "payments" / String / "refund")
                .and(warp::post())
                .map(|_payment: String| {
                    let id = format!("rfnd_{}", uuid::Uuid::new_v4().simple());
                    warp::reply::json(&json!({ "id": id, "status": "processed" }))
                });
            let routes = login
                .or(quote)
                .or(create_order)
                .or(order_payments)
                .or(refund);
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                .await
                .expect("bind provider stand-in");
            send.send(listener.local_addr().expect("stand-in address"))
                .expect("report stand-in address");
            warp::serve(routes).incoming(listener).run().await;
        });
    });
    receive.recv().expect("provider stand-in did not start")
}
