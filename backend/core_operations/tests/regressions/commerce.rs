//! Opt-in, isolated-storage regressions. See README.md before running.
//! Reuses the launch-concurrency seeds, real handlers, and gateway cache helper.
use super::*;
use core_db_entities::entity::{invoices, outbox_events, refunds, transactions, webhook_events};
use core_operations::handlers::webhooks::replay_webhook_by_id;
use core_operations::procedures::orders::place_order;
use proto::proto::core::PlaceOrderRequest;
use sea_orm::{DatabaseConnection, PaginatorTrait};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use warp::Filter;

#[path = "checkout_and_refunds.rs"]
mod checkout_and_refunds;
#[path = "critical_fixes.rs"]
mod critical_fixes;
#[path = "encrypted_database.rs"]
mod encrypted_database;
#[path = "jobs_and_alerts.rs"]
mod jobs_and_alerts;
#[path = "limits_and_privacy.rs"]
mod limits_and_privacy;
#[path = "money_and_stock.rs"]
mod money_and_stock;
#[path = "order_limits.rs"]
mod order_limits;
#[path = "order_review.rs"]
mod order_review;
#[path = "payments_and_accounts.rs"]
mod payments_and_accounts;
#[path = "razorpay_sandbox.rs"]
mod razorpay_sandbox;
#[path = "shipping_status.rs"]
mod shipping_status;
#[path = "tables_and_options.rs"]
mod tables_and_options;

const SECRET: &str = "regression-only-checkout-secret";
const WEBHOOK_SECRET: &str = "regression-only-webhook-secret";
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// Local runs read only backend/.env. GitHub Actions may use its ephemeral MySQL
// service through TEST_DATABASE_URL when that file is absent. Never use DATABASE_URL.
fn repo_setting(name: &str) -> Option<String> {
    dotenvy::from_path_iter(concat!(env!("CARGO_MANIFEST_DIR"), "/../.env"))
        .ok()?
        .filter_map(Result::ok)
        .find_map(|(key, value)| (key == name).then_some(value))
}

fn isolated_db_url() -> String {
    super::integration_common::disable_real_messages();
    assert_eq!(
        std::env::var("COMMERCE_TEST_ISOLATED_STORAGE").as_deref(),
        Ok("1"),
        "explicit confirmation of an isolated migrated MySQL schema is required"
    );
    let env_file = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.env"));
    let github_ci = std::env::var("CI").as_deref() == Ok("true")
        && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true");
    let ci_fallback = github_ci && !env_file.exists();
    let url = if ci_fallback {
        std::env::var("TEST_DATABASE_URL").expect("CI needs TEST_DATABASE_URL")
    } else {
        repo_setting("TEST_DATABASE_URL").expect("backend/.env needs TEST_DATABASE_URL")
    };
    assert!(
        url.starts_with("mysql://"),
        "transaction regressions require MySQL"
    );
    // Reject aliases to the live schema too (different users/hosts are not isolation).
    let schema = |u: &str| {
        u.rsplit('/')
            .next()
            .unwrap_or("")
            .split('?')
            .next()
            .unwrap_or("")
            .to_owned()
    };
    if ci_fallback {
        let authority = url.split('/').nth(2).unwrap_or("");
        assert!(
            authority.ends_with("@127.0.0.1:3306") && schema(&url) == "SUDATTAS",
            "CI fallback must target the ephemeral local SUDATTAS schema"
        );
    }
    for live in [
        repo_setting("DATABASE_URL"),
        std::env::var("DATABASE_URL").ok(),
    ]
    .into_iter()
    .flatten()
    {
        assert_ne!(
            url, live,
            "TEST_DATABASE_URL must differ from the live database"
        );
        assert_ne!(
            schema(&url),
            schema(&live),
            "test schema must have a distinct name"
        );
    }
    let address = url.split('?').next().unwrap_or("");
    format!("{address}?ssl-mode=REQUIRED")
}

async fn isolated_db() -> DatabaseConnection {
    Database::connect(isolated_db_url())
        .await
        .unwrap_or_else(|_| panic!("isolated MySQL connection failed"))
}

struct Env(Vec<(String, Option<String>)>);
impl Env {
    fn new() -> Self {
        Self(Vec::new())
    }
    fn set(&mut self, key: &str, value: impl AsRef<str>) {
        self.0.push((key.into(), std::env::var(key).ok()));
        std::env::set_var(key, value.as_ref());
    }
}
impl Drop for Env {
    fn drop(&mut self) {
        for (key, value) in self.0.iter().rev() {
            if let Some(value) = value {
                std::env::set_var(key, value);
            } else {
                std::env::remove_var(key);
            }
        }
    }
}

#[derive(Default)]
struct ProviderState {
    orders: Vec<String>,
    refunds: Vec<String>,
    accepted_refunds: std::collections::HashMap<String, String>,
    payment_status: String,
    payment_order: String,
    reject_pin: bool,
    quote_calls: usize,
    timeout_order_once: bool,
    /// Answer new payment orders with this HTTP status instead of accepting them.
    refuse_orders: Option<u16>,
    timeout_refund_once: bool,
    /// Answer refund requests with this HTTP status and error code instead of accepting them.
    refuse_refunds: Option<(u16, &'static str)>,
    /// What `GET /payments/{id}/refunds` lists.
    listed_refunds: Vec<Value>,
    refund_pending: bool,
    /// Accepted refunds by id, as `GET /refunds/{id}` answers them, and how often it was asked.
    refund_details: std::collections::HashMap<String, Value>,
    refund_lookups: usize,
    refund_lookup_down: bool,
    order_payments: Vec<Value>,
    order_lookup_down: bool,
    /// Answer order payment lookups this late.
    order_lookup_delay_ms: u64,
    /// What `GET /courier/track/awb/{awb}` answers.
    tracking: Value,
    /// Tracking numbers that were looked up, and those whose lookup fails.
    lookups: Vec<String>,
    failing_lookups: Vec<String>,
    /// Exchange pickups that were created, by order id, and whether to refuse new ones.
    return_pickups: Vec<String>,
    refuse_return_pickups: bool,
}
struct Provider {
    state: Arc<Mutex<ProviderState>>,
    task: tokio::task::JoinHandle<()>,
    _env: Env,
}
impl Drop for Provider {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Provider {
    async fn start() -> Self {
        let state = Arc::new(Mutex::new(ProviderState {
            payment_status: "captured".into(),
            ..Default::default()
        }));
        let shared = state.clone();
        let route = warp::path::full()
            .and(warp::method())
            .and(warp::header::optional::<String>("x-refund-idempotency"))
            .and(warp::body::bytes())
            .and_then(
                move |path: warp::path::FullPath,
                      method: warp::http::Method,
                      key: Option<String>,
                      request: warp::hyper::body::Bytes| {
                    let shared = shared.clone();
                    async move {
                        let wait = {
                            let s = shared.lock().unwrap();
                            let lookup = path.as_str().starts_with("/v1/orders/");
                            if lookup { s.order_lookup_delay_ms } else { 0 }
                        };
                        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                        let (body, timeout) = {
                            let mut s = shared.lock().unwrap();
                            let p = path.as_str().trim_end_matches('/');
                            if p == "/v1/orders" && method == warp::http::Method::POST {
                                if let Some(code) = s.refuse_orders {
                                    return Ok(warp::reply::with_status(
                                        warp::reply::json(
                                            &json!({"error":{"description":"secret detail"}}),
                                        ),
                                        warp::http::StatusCode::from_u16(code).unwrap(),
                                    ));
                                }
                                let id = format!("order_{}", uuid::Uuid::new_v4().simple());
                                s.orders.push(id.clone()); // Acceptance happens BEFORE response loss.
                                let timeout = std::mem::take(&mut s.timeout_order_once);
                                (json!({"id":id}), timeout)
                            } else if p.starts_with("/v1/orders/") && p.ends_with("/payments") {
                                let gateway = p.split('/').nth(3).unwrap_or_default();
                                let body = if s.order_lookup_down {
                                    json!({"unexpected": "outage page"})
                                } else {
                                    let items: Vec<_> = s
                                        .order_payments
                                        .iter()
                                        .filter(|payment| payment["order_id"] == gateway)
                                        .collect();
                                    json!({"entity":"collection","items":items})
                                };
                                (body, false)
                            } else if p.ends_with("/refund") {
                                let key = key.unwrap_or_default();
                                s.refunds.push(key.clone());
                                if let Some((code, reason)) = s.refuse_refunds {
                                    let body = json!({"error":{"code":reason,
                                        "description":"Your account does not have enough balance"}});
                                    return Ok(warp::reply::with_status(
                                        warp::reply::json(&body),
                                        warp::http::StatusCode::from_u16(code).unwrap(),
                                    ));
                                }
                                let id = s
                                    .accepted_refunds
                                    .entry(key)
                                    .or_insert_with(|| {
                                        format!("rfnd_{}", uuid::Uuid::new_v4().simple())
                                    })
                                    .clone();
                                let status = if s.refund_pending {
                                    "pending"
                                } else {
                                    "processed"
                                };
                                let body = json!({"id":id,"status":status});
                                let request: Value =
                                    serde_json::from_slice(&request).unwrap_or_default();
                                let details = json!({"id":id,"payment_id":p.split('/').nth(3),
                                    "amount":request["amount"],"currency":"INR"});
                                s.refund_details.insert(id, details);
                                let timeout = std::mem::take(&mut s.timeout_refund_once);
                                (body, timeout)
                            } else if let Some(id) = p.strip_prefix("/v1/refunds/") {
                                s.refund_lookups += 1;
                                let mut body = s.refund_details[id].clone();
                                body["status"] = json!(if s.refund_pending {
                                    "pending"
                                } else {
                                    "processed"
                                });
                                if s.refund_lookup_down {
                                    body = json!({"unexpected": "outage page"});
                                }
                                (body, false)
                            } else if p.starts_with("/v1/payments/") && p.ends_with("/refunds") {
                                (json!({"items": s.listed_refunds}), false)
                            } else if p.starts_with("/v1/payments/") {
                                (
                                    json!({"id":p.rsplit('/').next(),"order_id":s.payment_order,
                                "amount":1000,"currency":"INR","status":s.payment_status,
                                "captured":s.payment_status == "captured"}),
                                    false,
                                )
                            } else if p.ends_with("/auth/login") {
                                (json!({"token":"regression-token"}), false)
                            } else if p.ends_with("/courier/serviceability") {
                                s.quote_calls += 1;
                                let couriers = if s.reject_pin {
                                    json!([])
                                } else {
                                    json!([{"courier_company_id":777,"courier_name":"Fixture",
                                    "freight_charge":1,"etd":"3 days"}])
                                };
                                (
                                    json!({"data":{"available_courier_companies":couriers}}),
                                    false,
                                )
                            } else if p.starts_with("/v1/external/courier/track/awb/") {
                                let awb = p.rsplit('/').next().unwrap_or_default().to_string();
                                s.lookups.push(awb.clone());
                                if s.failing_lookups.contains(&awb) {
                                    return Ok(warp::reply::with_status(
                                        warp::reply::json(&json!({"message": "no such AWB"})),
                                        warp::http::StatusCode::NOT_FOUND,
                                    ));
                                }
                                (s.tracking.clone(), false)
                            } else if p.ends_with("/settings/company/pickup") {
                                let here = json!({"pickup_location": "Fixture", "name": "Shop",
                                    "address": "1 Test Road", "city": "Bengaluru", "state": "KA",
                                    "country": "India", "pin_code": "560001",
                                    "phone": "9000000000", "email": "shop@example.invalid"});
                                (json!({"data":{"shipping_address":[here]}}), false)
                            } else if p.ends_with("/orders/create/return") {
                                if s.refuse_return_pickups {
                                    return Ok(warp::reply::with_status(
                                        warp::reply::json(&json!({"message": "refused"})),
                                        warp::http::StatusCode::UNPROCESSABLE_ENTITY,
                                    ));
                                }
                                let n = s.return_pickups.len() + 1;
                                s.return_pickups.push(n.to_string());
                                (json!({"order_id": 5000 + n, "shipment_id": 6000 + n}), false)
                            } else if p.ends_with("/courier/assign/awb") {
                                let awb = format!("RTN{}", uuid::Uuid::new_v4().simple());
                                (
                                    json!({"awb_assign_status":1,"response":{"data":
                                        {"awb_code":awb,"courier_name":"Fixture"}}}),
                                    false,
                                )
                            } else {
                                panic!("unexpected provider path: {p}");
                            }
                        };
                        if timeout {
                            // Intentionally never respond: exercise the real client's 15s timeout,
                            // not a synthetic HTTP error. Server task is aborted by the fixture.
                            std::future::pending::<()>().await;
                        }
                        Ok::<_, std::convert::Infallible>(warp::reply::with_status(
                            warp::reply::json(&body),
                            warp::http::StatusCode::OK,
                        ))
                    }
                },
            );
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("bind provider fake");
        let addr = listener.local_addr().expect("provider fake address");
        let server = warp::serve(route).incoming(listener).run();
        let mut env = Env::new();
        env.set("RAZORPAY_KEY_ID", "rzp_test_regression");
        env.set("RAZORPAY_KEY_SECRET", SECRET);
        env.set("RAZORPAY_WEBHOOK_SECRET", WEBHOOK_SECRET);
        env.set("SHIPROCKET_WEBHOOK_SECRET", WEBHOOK_SECRET);
        env.set("RAZORPAY_API_BASE", format!("http://{addr}/v1"));
        env.set("SHIPROCKET_API_BASE", format!("http://{addr}/v1/external"));
        env.set("SHIPROCKET_EMAIL", "fixture@example.invalid");
        env.set("SHIPROCKET_PASSWORD", "fixture-only");
        env.set("SHIPROCKET_PICKUP_POSTCODE", "560001");
        env.set("SHIPROCKET_PICKUP_LOCATION", "Fixture");
        env.set("FREE_SHIPPING_THRESHOLD_MINOR", "999");
        env.set("REFUND_MAX_ATTEMPTS", "5");
        Self {
            state,
            task: tokio::spawn(server),
            _env: env,
        }
    }
}

fn signed(body: &str, secret: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(body.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

async fn checkout_fixture(db: &DatabaseConnection) -> (PlaceOrderRequest, i64) {
    let txn = db.begin().await.unwrap();
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let user_id = seed_user(&txn, &tag).await;
    ensure_order_status_row(&txn, "pending").await;
    ensure_order_status_row(&txn, "confirmed").await;
    let variant = seed_variant(&txn, &tag, 1000, 5).await;
    let address = seed_address(&txn, user_id, &tag).await;
    let row = core_operations::handlers::cart::create_cart_item(
        &txn,
        Request::new(CreateCartItemRequest {
            user_id: Some(user_id),
            session_id: None,
            variant_id: variant,
            quantity: 1,
        }),
    )
    .await
    .unwrap()
    .into_inner()
    .items
    .remove(0);
    txn.commit().await.unwrap();
    (
        PlaceOrderRequest {
            user_id,
            shipping_address_id: address,
            selected_cart_ids: vec![row.cart_id],
            coupon_code: None,
            payment_mode: Some("prepaid".into()),
        },
        variant,
    )
}

async fn checkout(
    db: &DatabaseConnection,
    payload: PlaceOrderRequest,
    key: &str,
) -> Result<i64, tonic::Status> {
    let mut req = Request::new(payload);
    req.metadata_mut()
        .insert("idempotency-key", key.parse().unwrap());
    Ok(place_order(db, req).await?.into_inner().items[0].order_id)
}

async fn count(db: &DatabaseConnection, sql: &str, id: i64) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        sql,
        [id.into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "n")
    .unwrap()
}
async fn order_count(db: &DatabaseConnection, user: i64) -> i64 {
    count(
        db,
        "SELECT COUNT(*) AS n FROM Orders WHERE UserID = ?",
        user,
    )
    .await
}
async fn stock(db: &DatabaseConnection, variant: i64) -> i64 {
    inventory::Entity::find()
        .filter(inventory::Column::VariantId.eq(variant))
        .one(db)
        .await
        .unwrap()
        .unwrap()
        .quantity_available
        .unwrap()
}

async fn cached_checkout(
    db: &DatabaseConnection,
    redis: &str,
    payload: PlaceOrderRequest,
    key: &str,
) -> Result<i64, graphql::resolvers::error::GqlError> {
    // Same gateway helper and operation name as the resolver, not a fake cache.
    graphql::idempotency::with_idempotency(Some(redis), "place_order", Some(key), || async {
        checkout(db, payload, key)
            .await
            .map_err(graphql::resolvers::error::map_err)
    })
    .await
}
async fn isolated_redis() -> String {
    assert_eq!(
        std::env::var("COMMERCE_TEST_ISOLATED_REDIS").as_deref(),
        Ok("1")
    );
    let url = std::env::var("TEST_REDIS_URL").expect("dedicated TEST_REDIS_URL required");
    assert!(
        url.starts_with("redis://127.0.0.1:") || url.starts_with("redis://localhost:"),
        "regression Redis must be explicitly local and isolated"
    );
    assert!(repo_setting("REDIS_URL").as_deref() != Some(url.as_str()));
    let client = redis::Client::open(url.as_str()).unwrap();
    let mut conn = client.get_multiplexed_async_connection().await.unwrap();
    let pong: String = redis::cmd("PING").query_async(&mut conn).await.unwrap();
    assert_eq!(pong, "PONG");
    url
}

#[tokio::test]
#[ignore = "isolated MySQL + Redis; intended to expose F1"]
async fn f1_gateway_cache_never_crosses_customer_boundary() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let redis = isolated_redis().await;
    let (a, _) = checkout_fixture(&db).await;
    let (b, _) = checkout_fixture(&db).await;
    let key = uuid::Uuid::new_v4().to_string();
    let a_id = cached_checkout(&db, &redis, a.clone(), &key).await.unwrap();
    // Simulate an entry left by the old gateway. The fixed gateway must ignore
    // it, even though it contains A's successful response under this shared key.
    let mut conn = redis::Client::open(redis.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let _: () = redis::cmd("SETEX")
        .arg(format!("idempotency:place_order:{key}"))
        .arg(60)
        .arg(serde_json::to_string(&a_id).unwrap())
        .query_async(&mut conn)
        .await
        .unwrap();
    let value: String = redis::cmd("GET")
        .arg(format!("idempotency:place_order:{key}"))
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(serde_json::from_str::<i64>(&value).unwrap(), a_id);
    let result = cached_checkout(&db, &redis, b.clone(), &key).await;
    let _: i64 = redis::cmd("DEL")
        .arg(format!("idempotency:place_order:{key}"))
        .query_async(&mut conn)
        .await
        .unwrap();
    if let Ok(id) = result {
        assert_ne!(id, a_id, "B received A's cached order");
        assert_eq!(
            orders::Entity::find_by_id(id)
                .one(&db)
                .await
                .unwrap()
                .unwrap()
                .user_id,
            b.user_id
        );
    }
    assert_eq!(order_count(&db, a.user_id).await, 1);
    assert!(order_count(&db, b.user_id).await <= 1);
}

#[tokio::test]
#[ignore = "isolated MySQL + Redis; intended to expose F1 payload aliasing"]
async fn f1_changed_payload_conflicts_even_on_cache_hit() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let redis = isolated_redis().await;
    let (a, _) = checkout_fixture(&db).await;
    let key = uuid::Uuid::new_v4().to_string();
    let id = cached_checkout(&db, &redis, a.clone(), &key).await.unwrap();
    let mut legacy = redis::Client::open(redis.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let _: () = redis::cmd("SETEX")
        .arg(format!("idempotency:place_order:{key}"))
        .arg(60)
        .arg(serde_json::to_string(&id).unwrap())
        .query_async(&mut legacy)
        .await
        .unwrap();
    let mut changed = a.clone();
    changed.payment_mode = Some("cod".into());
    let result = cached_checkout(&db, &redis, changed, &key).await;
    let mut conn = redis::Client::open(redis.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let _: i64 = redis::cmd("DEL")
        .arg(format!("idempotency:place_order:{key}"))
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(order_count(&db, a.user_id).await, 1);
    let err = result.expect_err("a different payload must not return cached success");
    assert!(matches!(
        err.code,
        graphql::resolvers::error::Code::AlreadyExists
            | graphql::resolvers::error::Code::FailedPrecondition
            | graphql::resolvers::error::Code::Aborted
    ));
}

#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F5"]
async fn f5_lost_response_retry_after_cart_deletion() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let (request, variant) = checkout_fixture(&db).await;
    let key = uuid::Uuid::new_v4().to_string();
    let _ = checkout(&db, request.clone(), &key).await.unwrap(); // discard response
    assert_eq!(
        cart::Entity::find()
            .filter(cart::Column::UserId.eq(request.user_id))
            .count(&db)
            .await
            .unwrap(),
        0
    );
    let committed = orders::Entity::find()
        .filter(orders::Column::UserId.eq(request.user_id))
        .one(&db)
        .await
        .unwrap()
        .unwrap()
        .order_id;
    // Calling the core entry point bypasses Redis entirely; durable recovery is required.
    let retry = checkout(&db, request.clone(), &key).await;
    assert_eq!(order_count(&db, request.user_id).await, 1);
    assert_eq!(stock(&db, variant).await, 4);
    assert_eq!(provider.state.lock().unwrap().orders.len(), 1);
    assert_eq!(
        retry.expect("committed request must survive an empty cart"),
        committed
    );
}

struct PaymentFixture {
    order: i64,
    user: i64,
    intent: i64,
    gateway: String,
    payment: String,
}
async fn payment_fixture(db: &DatabaseConnection) -> PaymentFixture {
    let txn = db.begin().await.unwrap();
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let user = seed_user(&txn, &tag).await;
    for name in [
        "pending",
        "confirmed",
        "refunded",
        "cancelled",
        "needs_review",
    ] {
        ensure_order_status_row(&txn, name).await;
    }
    let variant = seed_variant(&txn, &tag, 1000, 5).await;
    let (order, _) = seed_order_with_line(&txn, &tag, user, variant, 1, None).await;
    txn.execute_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        "UPDATE Orders SET payment_method = 'prepaid' WHERE OrderID = ?",
        [order.into()],
    ))
    .await
    .unwrap();
    let gateway = format!("order_{tag}");
    let response = create_payment_intent(
        &txn,
        Request::new(CreatePaymentIntentRequest {
            razorpay_order_id: Some(gateway.clone()),
            order_id: order,
            user_id: user,
            amount_paise: 1000,
            currency: Some("INR".into()),
        }),
    )
    .await
    .unwrap()
    .into_inner();
    let intent = response.items[0].intent_id;
    txn.commit().await.unwrap();
    PaymentFixture {
        order,
        user,
        intent,
        gateway,
        payment: format!("pay_{tag}"),
    }
}
fn capture_body(f: &PaymentFixture) -> Value {
    json!({"event":"payment.captured","payload":{"payment":{"entity":{
        "id":f.payment,"order_id":f.gateway,"amount":1000,"currency":"INR","status":"captured","captured":true}}}})
}
fn webhook_request(body: Value, event_id: &str) -> IngestWebhookRequest {
    let event = body["event"].as_str().unwrap().to_owned();
    let raw = body.to_string();
    IngestWebhookRequest {
        provider: "razorpay".into(),
        event_type: event,
        webhook_id: event_id.into(),
        provider_event_id: Some(event_id.into()),
        signature_verified: true,
        raw_signature: Some(signed(&raw, WEBHOOK_SECRET)),
        payload_json: raw,
    }
}
async fn ingest(
    db: &DatabaseConnection,
    req: IngestWebhookRequest,
) -> Result<proto::proto::core::WebhookEventsResponse, tonic::Status> {
    // Match the gRPC entry point's commit-on-Ok semantics, including Failed event rows.
    let txn = db.begin().await.unwrap();
    let result = ingest_webhook(&txn, Request::new(req)).await;
    match result {
        Ok(response) => {
            txn.commit().await.unwrap();
            Ok(response.into_inner())
        }
        Err(err) => {
            txn.rollback().await.unwrap();
            Err(err)
        }
    }
}
async fn callback(db: &DatabaseConnection, f: &PaymentFixture) -> Result<(), tonic::Status> {
    let txn = db.begin().await.unwrap();
    let result = core_operations::handlers::payment_intents::verify_razorpay_payment(
        &txn,
        Request::new(VerifyRazorpayPaymentRequest {
            order_id: f.order,
            razorpay_order_id: f.gateway.clone(),
            razorpay_payment_id: f.payment.clone(),
            razorpay_signature: compute_signature(&f.gateway, &f.payment, SECRET),
        }),
    )
    .await;
    match result {
        Ok(_) => {
            txn.commit().await.unwrap();
            Ok(())
        }
        Err(err) => {
            txn.rollback().await.unwrap();
            Err(err)
        }
    }
}
async fn effects(db: &DatabaseConnection, f: &PaymentFixture) -> (u64, u64, u64) {
    let ledger = transactions::Entity::find()
        .filter(transactions::Column::UserId.eq(f.user))
        .filter(transactions::Column::Type.eq("razorpay_payment"))
        .all(db)
        .await
        .unwrap();
    if !ledger.is_empty() {
        assert_eq!(
            ledger
                .iter()
                .map(|r| r.amount)
                .sum::<rust_decimal::Decimal>(),
            rust_decimal::Decimal::new(1000, 2),
            "ledger must contain exactly the paid amount"
        );
    }
    (
        ledger.len() as u64,
        outbox_events::Entity::find()
            .filter(outbox_events::Column::AggregateId.eq(f.order.to_string()))
            .filter(outbox_events::Column::EventType.eq("InvoiceRequested"))
            .count(db)
            .await
            .unwrap(),
        outbox_events::Entity::find()
            .filter(outbox_events::Column::AggregateId.eq(f.order.to_string()))
            .filter(outbox_events::Column::AggregateType.eq("order"))
            .filter(outbox_events::Column::EventType.eq("PaymentCaptured"))
            .count(db)
            .await
            .unwrap(),
    )
}
async fn assert_unpaid(db: &DatabaseConnection, f: &PaymentFixture) {
    let order = orders::Entity::find_by_id(f.order)
        .one(db)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(order.payment_status, Some(PaymentStatus::Captured));
    assert_eq!(order.fulfillment_status, FulfillmentStatus::NotCreated);
    assert_eq!(effects(db, f).await, (0, 0, 0));
    assert_eq!(
        count(
            db,
            "SELECT COUNT(*) AS n FROM Shipments WHERE order_id = ?",
            f.order
        )
        .await,
        0
    );
}
/// Money that arrived after the stock was released: no sale, and all of it goes back.
async fn assert_late_payment_refunded(db: &DatabaseConnection, f: &PaymentFixture) {
    assert_eq!(effects(db, f).await, (0, 0, 0));
    worker(db).await;
    refund_totals(db, f, 1, 1000).await;
    assert_eq!(order_status(db, f.order).await, "refunded");
}
async fn assert_paid_once(db: &DatabaseConnection, f: &PaymentFixture) {
    assert_eq!(
        orders::Entity::find_by_id(f.order)
            .one(db)
            .await
            .unwrap()
            .unwrap()
            .payment_status,
        Some(PaymentStatus::Captured)
    );
    assert_eq!(effects(db, f).await, (1, 1, 1));
}
fn assert_event_processed(response: proto::proto::core::WebhookEventsResponse) {
    assert_eq!(response.items.len(), 1);
    assert_eq!(
        response.items[0].status, "processed",
        "Ok alone does not establish business success"
    );
}

#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F2"]
async fn f2_authorised_signature_is_not_capture() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    provider.state.lock().unwrap().payment_status = "authorized".into();
    let f = payment_fixture(&db).await;
    provider.state.lock().unwrap().payment_order = f.gateway.clone();
    let _ = callback(&db, &f).await; // Either pending acknowledgement or explicit rejection is OK.
    let txn = db.begin().await.unwrap();
    // Advance only the supplied clock, so cancellation-window timing cannot hide
    // an incorrectly permitted unpaid shipment. This validator performs no I/O to providers.
    let booking = core_operations::handlers::shipments::validate_order_can_be_booked(
        &txn,
        f.order,
        Utc::now() + Duration::days(365),
        false,
    )
    .await;
    txn.rollback().await.unwrap();
    assert!(
        booking.is_err(),
        "authorised-only payment must not pass fulfilment eligibility"
    );
    assert_unpaid(&db, &f).await;
    provider.state.lock().unwrap().payment_status = "captured".into();
    let event = format!("capture_{}", f.order);
    assert_event_processed(
        ingest(&db, webhook_request(capture_body(&f), &event))
            .await
            .unwrap(),
    );
    assert_event_processed(
        ingest(&db, webhook_request(capture_body(&f), &event))
            .await
            .unwrap(),
    );
    assert_paid_once(&db, &f).await;
}

// Extend the old overlap scenario using its existing seeds, now with a valid raw
// signature, a coordinated start, and accounting/outbox assertions.
pub(super) async fn overlap(mode: u8) {
    let _lock = ENV_LOCK.lock().await;
    // ingest_webhook logs a sanitized Status, while map_db_error_to_status logs
    // the actual constraint through log::error!. try_init also installs the log
    // bridge; a scoped tracing subscriber alone loses that diagnostic. This is
    // test-process-only and restricted to errors/warnings for these handlers.
    let _ = tracing_subscriber::fmt()
        .with_env_filter("core_operations::handlers::webhooks=warn,core_operations::handlers::db_errors=error,core_operations::handlers::invoices=warn")
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .try_init();
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    provider.state.lock().unwrap().payment_order = f.gateway.clone();
    let req = webhook_request(capture_body(&f), &format!("overlap_{}", f.order));
    if mode == 0 {
        callback(&db, &f).await.unwrap();
        assert_event_processed(ingest(&db, req).await.unwrap());
    } else if mode == 1 {
        assert_event_processed(ingest(&db, req).await.unwrap());
        callback(&db, &f).await.unwrap();
    } else {
        let barrier = tokio::sync::Barrier::new(2);
        let (a, b) = tokio::join!(
            async {
                barrier.wait().await;
                callback(&db, &f).await
            },
            async {
                barrier.wait().await;
                ingest(&db, req).await
            }
        );
        a.unwrap();
        assert_event_processed(b.unwrap());
    }
    assert_paid_once(&db, &f).await;
}
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn callback_then_webhook_once() {
    overlap(0).await;
}
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn webhook_then_callback_once() {
    overlap(1).await;
}

#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F3"]
async fn f3_tampered_event_cannot_be_blessed_by_replay() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    let key = format!("tampered_{}", f.order);
    let mut req = webhook_request(capture_body(&f), &key);
    req.payload_json.push(' '); // JSON semantics unchanged; raw bytes/signature no longer match.
    let result = ingest(&db, req).await;
    if let Ok(response) = result {
        assert!(response.items.iter().all(|e| e.status != "processed"));
    }
    assert_unpaid(&db, &f).await;
    let txn = db.begin().await.unwrap();
    let replay = replay_webhook_by_id(&txn, &key).await;
    if replay.is_ok() {
        txn.commit().await.unwrap();
    } else {
        txn.rollback().await.unwrap();
    }
    assert_unpaid(&db, &f).await;
}

#[tokio::test]
#[ignore = "isolated MySQL with TRIGGER privilege; intended to expose F3"]
async fn f3_halfway_failure_rolls_back_and_replay_converges() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = payment_fixture(&db).await;
    let trigger = format!("regression_ledger_{}", f.order);
    // The ledger entry follows payment-intent and order financial-state updates.
    db.execute_unprepared(&format!("CREATE TRIGGER `{trigger}` BEFORE INSERT ON Transactions FOR EACH ROW BEGIN IF NEW.UserID = {} THEN SET @regression_ledger_failed = 1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'regression ledger failure'; END IF; END", f.user)).await.unwrap();
    let key = format!("halfway_{}", f.order);
    let txn = db.begin().await.unwrap();
    txn.execute_unprepared("SET @regression_ledger_failed = 0")
        .await
        .unwrap();
    let result = ingest_webhook(&txn, Request::new(webhook_request(capture_body(&f), &key))).await;
    // Session variables survive rollback. Read on the SAME connection to prove this
    // specific fault was reached, rather than accepting any earlier fixture error.
    let fault_seen: i64 = txn
        .query_one_raw(Statement::from_string(
            sea_orm::DbBackend::MySql,
            "SELECT CAST(@regression_ledger_failed AS SIGNED) AS n".to_owned(),
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "n")
        .unwrap();
    if result.is_ok() {
        txn.commit().await.unwrap();
    } else {
        txn.rollback().await.unwrap();
    }
    // Remove injected failure before any behavioural assertion, including expected failures.
    db.execute_unprepared(&format!("DROP TRIGGER `{trigger}`"))
        .await
        .unwrap();
    assert_eq!(
        fault_seen, 1,
        "test must reach the injected financial-finalisation failure"
    );
    if result.is_ok() {
        let event = webhook_events::Entity::find()
            .filter(webhook_events::Column::WebhookId.eq(&key))
            .one(&db)
            .await
            .unwrap()
            .expect("successful acknowledgement needs a durable retry record");
        assert_eq!(event.status, Some(PaymentIntentStatus::Failed));
    }
    assert_unpaid(&db, &f).await;
    let intent = payment_intents::Entity::find_by_id(f.intent)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        intent.status,
        PaymentIntentStatus::Pending,
        "early financial write must roll back"
    );
    // Redelivery uses the exact original signed event, not a manufactured verified flag.
    assert_event_processed(
        ingest(&db, webhook_request(capture_body(&f), &key))
            .await
            .unwrap(),
    );
    assert_event_processed(
        ingest(&db, webhook_request(capture_body(&f), &key))
            .await
            .unwrap(),
    );
    assert_paid_once(&db, &f).await;
}

async fn refund_event(
    db: &DatabaseConnection,
    f: &PaymentFixture,
    id: &str,
    amount: i64,
    status: &str,
) {
    let event = if status == "processed" {
        "refund.processed"
    } else {
        "refund.created"
    };
    let body = json!({"event":event,"payload":{"refund":{"entity":{
        "id":id,"payment_id":f.payment,"amount":amount,"currency":"INR","status":status}}}});
    let key = format!("evt_{}", uuid::Uuid::new_v4().simple());
    let response = ingest(db, webhook_request(body, &key)).await.unwrap();
    assert!(
        response.items.iter().all(|r| r.status == "processed"),
        "refund event must converge, not merely return Ok"
    );
}
async fn refund_totals(db: &DatabaseConnection, f: &PaymentFixture, rows: usize, total: i64) {
    let rows_found = refunds::Entity::find()
        .filter(refunds::Column::OrderId.eq(f.order))
        .all(db)
        .await
        .unwrap();
    assert_eq!(rows_found.len(), rows);
    assert!(rows_found
        .iter()
        .all(|r| r.status == Some(PaymentIntentStatus::Processed)));
    assert_eq!(
        rows_found
            .iter()
            .map(|r| i64::from(r.amount_paise))
            .sum::<i64>(),
        total
    );
}
async fn paid_fixture(db: &DatabaseConnection) -> PaymentFixture {
    let f = payment_fixture(db).await;
    ingest(
        db,
        webhook_request(capture_body(&f), &format!("paid_{}", f.order)),
    )
    .await
    .unwrap();
    assert_paid_once(db, &f).await;
    f
}
#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F4"]
async fn f4_pending_then_processed_promotes_same_refund() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = format!("rfnd_{}", f.order);
    refund_event(&db, &f, &id, 400, "pending").await;
    refund_event(&db, &f, &id, 400, "processed").await;
    refund_totals(&db, &f, 1, 400).await;
}
#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F4"]
async fn f4_stale_pending_cannot_downgrade_processed() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = format!("rfnd_{}", f.order);
    refund_event(&db, &f, &id, 400, "processed").await;
    refund_event(&db, &f, &id, 400, "pending").await;
    refund_totals(&db, &f, 1, 400).await;
}
#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F4"]
async fn f4_duplicate_processed_after_full_refund_is_successful_noop() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = format!("rfnd_{}", f.order);
    refund_event(&db, &f, &id, 1000, "processed").await;
    refund_event(&db, &f, &id, 1000, "processed").await;
    refund_totals(&db, &f, 1, 1000).await;
}
#[tokio::test]
#[ignore = "isolated MySQL; preserves distinct-refund accounting"]
async fn f4_two_partial_refunds_count_each_amount_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _p = Provider::start().await;
    let f = paid_fixture(&db).await;
    for (suffix, amount) in [("a", 300), ("b", 400), ("a", 300), ("b", 400)] {
        refund_event(
            &db,
            &f,
            &format!("rfnd_{}_{suffix}", f.order),
            amount,
            "processed",
        )
        .await;
    }
    refund_totals(&db, &f, 2, 700).await;
}

#[tokio::test]
#[ignore = "isolated MySQL; real client timeout against loopback fake (~15s)"]
async fn accepted_order_timeout_is_recovered_or_explicitly_unresolved() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    p.state.lock().unwrap().timeout_order_once = true;
    let (req, variant) = checkout_fixture(&db).await;
    let key = uuid::Uuid::new_v4().to_string();
    assert!(checkout(&db, req.clone(), &key).await.is_err());
    assert_eq!(
        p.state.lock().unwrap().orders.len(),
        1,
        "provider accepted the lost operation"
    );
    let retry = checkout(&db, req.clone(), &key).await;
    assert_eq!(
        p.state.lock().unwrap().orders.len(),
        1,
        "must not blindly submit a second external order"
    );
    if let Ok(order) = retry {
        let intent = payment_intents::Entity::find()
            .filter(payment_intents::Column::OrderId.eq(order))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(intent.razorpay_order_id, p.state.lock().unwrap().orders[0]);
        assert_eq!(order_count(&db, req.user_id).await, 1);
        assert_eq!(stock(&db, variant).await, 4);
    } else {
        assert_eq!(order_count(&db, req.user_id).await, 0);
        assert_eq!(stock(&db, variant).await, 5);
        let row = db.query_one_raw(Statement::from_sql_and_values(sea_orm::DbBackend::MySql,
            "SELECT state,fingerprint FROM CheckoutAttemptsV2 WHERE customer_id=? AND operation='place_order' AND request_key=?",
            [req.user_id.into(),key.into()])).await.unwrap().unwrap();
        assert_eq!(
            row.try_get::<String>("", "state").unwrap(),
            "needs_review",
            "generic Failed is not an explicit durable unresolved/reconciliation state"
        );
        assert!(
            !row.try_get::<String>("", "fingerprint").unwrap().is_empty(),
            "reconciliation needs the original request identity"
        );
    }
}

#[tokio::test]
#[ignore = "isolated MySQL; intended to expose F7"]
async fn f7_free_shipping_still_requires_serviceable_pin() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    p.state.lock().unwrap().reject_pin = true;
    let (req, variant) = checkout_fixture(&db).await;
    let result = checkout(&db, req.clone(), &uuid::Uuid::new_v4().to_string()).await;
    {
        let state = p.state.lock().unwrap();
        assert_eq!(
            state.orders.len(),
            0,
            "unsupported destination must be blocked before Razorpay"
        );
        assert!(
            state.quote_calls > 0,
            "free shipping does not imply serviceability"
        );
    }
    assert!(result.is_err());
    assert_eq!(order_count(&db, req.user_id).await, 0);
    assert_eq!(stock(&db, variant).await, 5);
}

async fn queue_refund(db: &DatabaseConnection, f: &PaymentFixture) -> i64 {
    // The public worker scans the whole schema. Refuse pre-existing runnable jobs;
    // never neutralize or delete another fixture's (or another user's) work.
    assert_eq!(count(db, "SELECT COUNT(*) AS n FROM RefundAttempts WHERE status IN ('pending_external','submitted','submitting') AND order_id <> ?", f.order).await,0,
        "refund-worker tests require an exclusive schema without unrelated runnable jobs");
    let txn = db.begin().await.unwrap();
    core_operations::order_state_machine::transition_order_status(
        &txn,
        f.order,
        core_operations::order_state_machine::OrderState::Cancelled,
        "regression_cancel",
        "system",
        None,
        None,
    )
    .await
    .unwrap();
    core_operations::cancellation_saga::run_order_settlement(&txn, f.order)
        .await
        .unwrap();
    txn.commit().await.unwrap();
    let rows = core_db_entities::entity::refund_attempts::Entity::find()
        .filter(core_db_entities::entity::refund_attempts::Column::OrderId.eq(f.order))
        .all(db)
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    rows[0].attempt_id
}
async fn worker(db: &DatabaseConnection) {
    core_operations::cancellation_saga::process_pending_refund_attempts(db, 1)
        .await
        .unwrap();
}
async fn attempt(
    db: &DatabaseConnection,
    id: i64,
) -> core_db_entities::entity::refund_attempts::Model {
    core_db_entities::entity::refund_attempts::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL; intended to expose F4 pending provider status"]
async fn f4_worker_pending_id_waits_for_processed_webhook() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().refund_pending = true;
    worker(&db).await;
    let after = attempt(&db, id).await;
    let pending_rows = refunds::Entity::find()
        .filter(refunds::Column::OrderId.eq(f.order))
        .all(&db)
        .await
        .unwrap();
    let gateway = after
        .gateway_refund_id
        .clone()
        .expect("accepted refund id must be retained");
    let submissions = p.state.lock().unwrap().refunds.len();
    // Finish the fixture before asserting the pending snapshot; a red regression
    // must not leave a claimable job that contaminates a later worker test.
    p.state.lock().unwrap().refund_pending = false;
    let body = json!({"event":"refund.processed","payload":{"refund":{"entity":{
        "id":gateway,"payment_id":f.payment,"amount":1000,"currency":"INR","status":"processed"}}}});
    let _ = ingest(
        &db,
        webhook_request(body, &format!("worker_refund_{}", f.order)),
    )
    .await;
    worker(&db).await;
    assert_ne!(
        after.status, "processed",
        "a pending provider response is not a settled refund"
    );
    assert!(matches!(
        after.status.as_str(),
        "submitted" | "pending_external" | "pending"
    ));
    assert!(pending_rows
        .iter()
        .all(|r| r.status != Some(PaymentIntentStatus::Processed)));
    assert_eq!(submissions, 1);
    assert_eq!(
        p.state.lock().unwrap().refunds.len(),
        1,
        "known refund id must prevent resubmission"
    );
    refund_totals(&db, &f, 1, 1000).await;
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL; loopback provider timeout (~15s)"]
async fn accepted_refund_timeout_requires_reconciliation_without_resubmission() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().timeout_refund_once = true;
    worker(&db).await;
    let first = attempt(&db, id).await;
    assert_ne!(first.status, "processed");
    assert_eq!(
        refunds::Entity::find()
            .filter(refunds::Column::OrderId.eq(f.order))
            .count(&db)
            .await
            .unwrap(),
        0
    );
    assert_eq!(p.state.lock().unwrap().refunds.len(), 1);
    worker(&db).await;
    let final_attempt = attempt(&db, id).await;
    {
        let state = p.state.lock().unwrap();
        assert_eq!(
            state.refunds.len(),
            1,
            "unknown provider outcome must not trigger a second POST"
        );
        assert!(!state.refunds[0].is_empty());
        assert_eq!(
            state.accepted_refunds.len(),
            1,
            "provider accepted the first submission"
        );
        assert!(state.accepted_refunds.contains_key(&first.idempotency_key));
    }
    assert_eq!(final_attempt.status, "needs_review");
    assert!(
        final_attempt.gateway_refund_id.is_none(),
        "the lost response did not establish a local provider ID"
    );
    assert!(
        final_attempt.provider_error.is_some(),
        "operator reconciliation needs an explicit reason"
    );
    assert_eq!(
        count(
            &db,
            "SELECT COUNT(*) AS n FROM RefundAttempts WHERE order_id = ?",
            f.order
        )
        .await,
        1
    );
    assert_eq!(
        refunds::Entity::find()
            .filter(refunds::Column::OrderId.eq(f.order))
            .count(&db)
            .await
            .unwrap(),
        0
    );
    worker(&db).await;
    assert_eq!(p.state.lock().unwrap().refunds.len(), 1);
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL; loopback timeout then authenticated recovery (~15s)"]
async fn ambiguous_refund_recovers_by_webhook_without_resubmitting() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let p = Provider::start().await;
    let f = paid_fixture(&db).await;
    let id = queue_refund(&db, &f).await;
    p.state.lock().unwrap().timeout_refund_once = true;
    worker(&db).await;
    let unresolved = attempt(&db, id).await;
    assert_eq!(unresolved.status, "needs_review");
    assert!(unresolved.provider_error.is_some());
    worker(&db).await;
    let gateway = {
        let state = p.state.lock().unwrap();
        assert_eq!(
            state.refunds.len(),
            1,
            "no blind second provider submission"
        );
        assert_eq!(state.accepted_refunds.len(), 1);
        state
            .accepted_refunds
            .get(&unresolved.idempotency_key)
            .unwrap()
            .clone()
    };
    assert_eq!(
        refunds::Entity::find()
            .filter(refunds::Column::OrderId.eq(f.order))
            .count(&db)
            .await
            .unwrap(),
        0
    );
    refund_event(&db, &f, &gateway, 1000, "processed").await;
    refund_event(&db, &f, &gateway, 1000, "processed").await;
    assert_eq!(attempt(&db, id).await.status, "processed");
    assert_eq!(
        attempt(&db, id).await.gateway_refund_id.as_deref(),
        Some(gateway.as_str())
    );
    assert_eq!(
        count(
            &db,
            "SELECT COUNT(*) AS n FROM RefundAttempts WHERE order_id = ?",
            f.order
        )
        .await,
        1
    );
    refund_totals(&db, &f, 1, 1000).await;
    worker(&db).await;
    assert_eq!(p.state.lock().unwrap().refunds.len(), 1);
}

// ---- Unpaid order hold: the item is reserved for 30 minutes, then goes back on sale. ----

struct Hold {
    order: i64,
    variant: i64,
    user: i64,
    gateway: String,
}

async fn held_order(db: &DatabaseConnection) -> Hold {
    let (payload, variant) = checkout_fixture(db).await;
    held_order_for(db, payload, variant).await
}

async fn held_order_for(db: &DatabaseConnection, payload: PlaceOrderRequest, variant: i64) -> Hold {
    let txn = db.begin().await.unwrap();
    for name in ["cancelled", "partially_cancelled", "needs_review"] {
        ensure_order_status_row(&txn, name).await;
    }
    txn.commit().await.unwrap();
    let user = payload.user_id;
    let order = checkout(db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let gateway = intent_of(db, order).await.razorpay_order_id;
    Hold {
        order,
        variant,
        user,
        gateway,
    }
}

async fn run_sql(db: &DatabaseConnection, sql: &str, values: Vec<sea_orm::Value>) {
    db.execute_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        sql,
        values,
    ))
    .await
    .unwrap();
}

async fn intent_of(
    db: &DatabaseConnection,
    order: i64,
) -> core_db_entities::entity::payment_intents::Model {
    use core_db_entities::entity::payment_intents;
    payment_intents::Entity::find()
        .filter(payment_intents::Column::OrderId.eq(order))
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

async fn hold_ended(db: &DatabaseConnection, order: i64, minutes_ago: i64) {
    run_sql(
        db,
        "UPDATE PaymentIntents SET expires_at = DATE_SUB(UTC_TIMESTAMP(), INTERVAL ? MINUTE) WHERE order_id = ?",
        vec![minutes_ago.into(), order.into()],
    )
    .await;
}

async fn run_expiry(db: &DatabaseConnection) {
    core_operations::procedures::stale_order_expiry::expire_stale_pending_orders(db, 25)
        .await
        .unwrap();
}

async fn bag_quantity(db: &DatabaseConnection, user: i64, variant: i64) -> i64 {
    db.query_one_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        "SELECT CAST(COALESCE(SUM(Quantity), 0) AS SIGNED) AS n FROM Cart WHERE UserID = ? AND VariantID = ?",
        [user.into(), variant.into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "n")
    .unwrap()
}

async fn order_status(db: &DatabaseConnection, order: i64) -> String {
    db.query_one_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        "SELECT s.StatusName AS name FROM Orders o JOIN OrderStatus s ON s.StatusID = o.StatusID WHERE o.OrderID = ?",
        [order.into()],
    ))
    .await
    .unwrap()
    .unwrap()
    .try_get("", "name")
    .unwrap()
}

async fn add_to_bag(db: &DatabaseConnection, user: i64, variant: i64, quantity: i64) -> i64 {
    let txn = db.begin().await.unwrap();
    let id = core_operations::handlers::cart::create_cart_item(
        &txn,
        Request::new(CreateCartItemRequest {
            user_id: Some(user),
            session_id: None,
            variant_id: variant,
            quantity,
        }),
    )
    .await
    .unwrap()
    .into_inner()
    .items[0]
        .cart_id;
    txn.commit().await.unwrap();
    id
}

async fn cancel(
    db: &DatabaseConnection,
    order: i64,
    acting_user_id: Option<i64>,
) -> Result<(), tonic::Status> {
    let txn = db.begin().await.unwrap();
    let result = core_operations::handlers::orders::delete_order(
        &txn,
        Request::new(proto::proto::core::DeleteOrderRequest {
            order_id: order,
            acting_user_id,
        }),
    )
    .await;
    match result {
        Ok(_) => {
            txn.commit().await.unwrap();
            Ok(())
        }
        Err(err) => {
            txn.rollback().await.unwrap();
            Err(err)
        }
    }
}

fn provider_payment(hold: &Hold, status: &str) -> Value {
    json!({"id":format!("pay_{}", uuid::Uuid::new_v4().simple()),"order_id":hold.gateway,
        "amount":1000,"currency":"INR","status":status,"captured":status == "captured"})
}

fn as_payment_fixture(hold: &Hold, intent: i64) -> PaymentFixture {
    PaymentFixture {
        order: hold.order,
        user: hold.user,
        intent,
        gateway: hold.gateway.clone(),
        payment: format!("pay_{}", uuid::Uuid::new_v4().simple()),
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_lasts_thirty_minutes_then_stock_and_bag_come_back_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    assert_eq!(stock(&db, hold.variant).await, 4);
    assert_eq!(bag_quantity(&db, hold.user, hold.variant).await, 0);
    let left = intent_of(&db, hold.order).await.expires_at - chrono::Utc::now();
    assert!(
        (28..=30).contains(&left.num_minutes()),
        "hold should be 30 minutes, got {left}"
    );

    run_expiry(&db).await;
    assert_eq!(
        stock(&db, hold.variant).await,
        4,
        "a running hold keeps the stock"
    );

    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    run_expiry(&db).await;
    assert_eq!(order_status(&db, hold.order).await, "cancelled");
    assert_eq!(stock(&db, hold.variant).await, 5);
    assert_eq!(bag_quantity(&db, hold.user, hold.variant).await, 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_length_follows_the_saved_setting_for_new_orders_only() {
    use core_operations::business_settings::{current, load, publish, save};
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let original = current();
    let before = held_order(&db).await;
    let before_expiry = intent_of(&db, before.order).await.expires_at;

    let mut changed = original.clone();
    changed.unpaid_order_hold_minutes = 45;
    save(&db, &serde_json::to_string(&changed).unwrap())
        .await
        .unwrap();
    publish(load(&db).await.unwrap());
    let after = held_order(&db).await;
    let left = intent_of(&db, after.order).await.expires_at - chrono::Utc::now();
    let before_expiry_now = intent_of(&db, before.order).await.expires_at;

    save(&db, &serde_json::to_string(&original).unwrap())
        .await
        .unwrap();
    publish(original);
    assert!(
        (43..=45).contains(&left.num_minutes()),
        "hold should be 45 minutes, got {left}"
    );
    assert_eq!(before_expiry_now, before_expiry);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_return_does_not_add_to_an_item_already_back_in_the_bag() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    add_to_bag(&db, hold.user, hold.variant, 3).await;
    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    assert_eq!(bag_quantity(&db, hold.user, hold.variant).await, 3);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_last_piece_goes_to_one_customer_then_the_next() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (a, variant) = checkout_fixture(&db).await;
    let (mut b, _) = checkout_fixture(&db).await;
    b.selected_cart_ids = vec![add_to_bag(&db, b.user_id, variant, 1).await];
    let txn = db.begin().await.unwrap();
    for name in ["cancelled", "needs_review"] {
        ensure_order_status_row(&txn, name).await;
    }
    txn.commit().await.unwrap();
    run_sql(
        &db,
        "UPDATE Inventory SET QuantityAvailable = 1 WHERE VariantID = ?",
        vec![variant.into()],
    )
    .await;

    let (first, second) = tokio::join!(
        checkout(&db, a.clone(), "last-piece-a"),
        checkout(&db, b.clone(), "last-piece-b")
    );
    assert!(
        first.is_ok() ^ second.is_ok(),
        "exactly one customer gets it"
    );
    assert_eq!(stock(&db, variant).await, 0);
    let (winner_order, winner, loser) = match (first, second) {
        (Ok(order), Err(_)) => (order, a, b),
        (Err(_), Ok(order)) => (order, b, a),
        _ => unreachable!(),
    };
    assert_eq!(
        bag_quantity(&db, loser.user_id, variant).await,
        1,
        "the other customer keeps it in their bag"
    );

    hold_ended(&db, winner_order, 1).await;
    run_expiry(&db).await;
    let loser_order = checkout(&db, loser.clone(), "last-piece-second-chance")
        .await
        .expect("released piece can be bought");
    assert_eq!(stock(&db, variant).await, 0);
    assert_eq!(bag_quantity(&db, winner.user_id, variant).await, 1);

    // The first customer's money turns up after the piece was sold to someone else.
    let intent = intent_of(&db, winner_order).await;
    let late = PaymentFixture {
        order: winner_order,
        user: winner.user_id,
        intent: intent.intent_id,
        gateway: intent.razorpay_order_id,
        payment: format!("pay_{}", uuid::Uuid::new_v4().simple()),
    };
    ingest(
        &db,
        webhook_request(capture_body(&late), &format!("late-{winner_order}")),
    )
    .await
    .unwrap();
    assert_late_payment_refunded(&db, &late).await;
    assert_eq!(stock(&db, variant).await, 0, "never oversold");
    assert_eq!(
        order_status(&db, loser_order).await,
        "active_sale",
        "the second customer's order is untouched"
    );
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_paid_order_is_confirmed_when_the_webhook_is_late() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let hold = held_order(&db).await;
    provider.state.lock().unwrap().order_payments.extend([
        provider_payment(&hold, "failed"),
        provider_payment(&hold, "captured"),
    ]);
    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    let intent = intent_of(&db, hold.order).await.intent_id;
    assert_paid_once(&db, &as_payment_fixture(&hold, intent)).await;
    assert_eq!(stock(&db, hold.variant).await, 4);
    assert_eq!(bag_quantity(&db, hold.user, hold.variant).await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_waits_while_payment_is_uncertain_but_not_forever() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;

    let authorized = held_order(&db).await;
    provider
        .state
        .lock()
        .unwrap()
        .order_payments
        .push(provider_payment(&authorized, "authorized"));
    hold_ended(&db, authorized.order, 1).await;
    run_expiry(&db).await;
    assert_eq!(stock(&db, authorized.variant).await, 4);
    hold_ended(&db, authorized.order, 24 * 60 + 1).await;
    run_expiry(&db).await;
    assert_eq!(stock(&db, authorized.variant).await, 5);

    let outage = held_order(&db).await;
    provider.state.lock().unwrap().order_lookup_down = true;
    hold_ended(&db, outage.order, 1).await;
    run_expiry(&db).await;
    assert_eq!(stock(&db, outage.variant).await, 4);
    hold_ended(&db, outage.order, 61).await;
    run_expiry(&db).await;
    assert_eq!(stock(&db, outage.variant).await, 5);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_customer_cancel_returns_the_bag_but_admin_or_paid_cancel_does_not() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;

    let own = held_order(&db).await;
    cancel(&db, own.order, Some(own.user)).await.unwrap();
    assert_eq!(order_status(&db, own.order).await, "cancelled");
    assert_eq!(stock(&db, own.variant).await, 5);
    assert_eq!(bag_quantity(&db, own.user, own.variant).await, 1);

    let admin = held_order(&db).await;
    cancel(&db, admin.order, None).await.unwrap();
    assert_eq!(stock(&db, admin.variant).await, 5);
    assert_eq!(bag_quantity(&db, admin.user, admin.variant).await, 0);

    let signed = held_order(&db).await;
    callback(&db, &as_payment_fixture(&signed, 0))
        .await
        .unwrap();
    cancel(&db, signed.order, Some(signed.user)).await.unwrap();
    assert_eq!(bag_quantity(&db, signed.user, signed.variant).await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_cancel_and_expiry_together_restore_stock_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    hold_ended(&db, hold.order, 1).await;
    let (_, _, cancelled) = tokio::join!(
        run_expiry(&db),
        run_expiry(&db),
        cancel(&db, hold.order, Some(hold.user))
    );
    let _ = cancelled; // Either side may win; the outcome must be the same.
    run_expiry(&db).await;
    assert_eq!(order_status(&db, hold.order).await, "cancelled");
    assert_eq!(stock(&db, hold.variant).await, 5);
    assert_eq!(bag_quantity(&db, hold.user, hold.variant).await, 1);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_releases_the_rest_of_a_partly_cancelled_order() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, kept) = checkout_fixture(&db).await;
    let (_, dropped) = checkout_fixture(&db).await;
    payload
        .selected_cart_ids
        .push(add_to_bag(&db, payload.user_id, dropped, 1).await);
    let hold = held_order_for(&db, payload, kept).await;
    let detail = count(
        &db,
        &format!("SELECT OrderDetailID AS n FROM OrderDetails WHERE OrderID = ? AND VariantID = {dropped}"),
        hold.order,
    )
    .await;
    let txn = db.begin().await.unwrap();
    core_operations::handlers::orders::cancel_order_items(
        &txn,
        Request::new(proto::proto::core::CancelOrderItemsRequest {
            order_id: hold.order,
            order_detail_ids: vec![detail],
            acting_user_id: Some(hold.user),
        }),
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
    assert_eq!(order_status(&db, hold.order).await, "partially_cancelled");

    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    assert_eq!(order_status(&db, hold.order).await, "cancelled");
    assert_eq!(stock(&db, kept).await, 5);
    assert_eq!(stock(&db, dropped).await, 5);
    assert_eq!(bag_quantity(&db, hold.user, kept).await, 1);
    assert_eq!(bag_quantity(&db, hold.user, dropped).await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn hold_payment_finished_after_release_is_refunded() {
    use core_db_entities::entity::sea_orm_active_enums::Status as IntentStatus;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let hold = held_order(&db).await;
    hold_ended(&db, hold.order, 1).await;
    run_expiry(&db).await;
    let late = as_payment_fixture(&hold, 0);
    callback(&db, &late).await.unwrap();
    let intent = intent_of(&db, hold.order).await;
    assert_eq!(intent.status, IntentStatus::NeedsReview);
    assert_eq!(intent.razorpay_payment_id.as_ref(), Some(&late.payment));
    ingest(
        &db,
        webhook_request(capture_body(&late), &format!("after-{}", hold.order)),
    )
    .await
    .unwrap();
    assert_late_payment_refunded(&db, &late).await;
    assert_eq!(stock(&db, hold.variant).await, 5);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn capped_coupon_charges_the_same_in_the_bag_and_on_the_order() {
    use core_operations::procedures::orders::estimate_checkout_shipping;
    use proto::proto::core::{EstimateCheckoutShippingRequest, ListActiveCouponsRequest};
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, variant) = checkout_fixture(&db).await;
    // Two pieces: a 2,000 paise bag, so 20% would be 400 without the cap.
    payload.selected_cart_ids = vec![add_to_bag(&db, payload.user_id, variant, 1).await];
    assert_eq!(bag_quantity(&db, payload.user_id, variant).await, 2);

    let code = format!("CAP{}", payload.user_id);
    let txn = db.begin().await.unwrap();
    let created = core_operations::handlers::coupons::create_coupon(
        &txn,
        Request::new(CreateCouponRequest {
            code: code.clone(),
            discount_type: "percentage".into(),
            discount_value: 20,
            min_order_value_paise: Some(500),
            max_discount_paise: Some(100),
            usage_limit: None,
            max_uses_per_customer: None,
            first_order_only: false,
            min_delivered_orders: None,
            starts_at: (Utc::now() - Duration::hours(1)).to_rfc3339(),
            ends_at: None,
        }),
    )
    .await
    .unwrap()
    .into_inner();
    assert_eq!(created.items[0].max_discount_paise, Some(100));
    let offers = core_operations::handlers::coupons::list_active_coupons(
        &txn,
        Request::new(ListActiveCouponsRequest { user_id: None }),
    )
    .await
    .unwrap()
    .into_inner();
    let offer = offers.items.iter().find(|c| c.code == code).unwrap();
    assert_eq!(offer.max_discount_paise, Some(100));
    txn.commit().await.unwrap();

    let estimate = estimate_checkout_shipping(
        &db,
        Request::new(EstimateCheckoutShippingRequest {
            shipping_address_id: payload.shipping_address_id,
            user_id: payload.user_id,
            coupon_code: Some(code.clone()),
            selected_cart_ids: payload.selected_cart_ids.clone(),
        }),
    )
    .await
    .unwrap()
    .into_inner();
    assert_eq!(estimate.order_total_paise, 1_900);

    payload.coupon_code = Some(code);
    let id = checkout(&db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let order = orders::Entity::find_by_id(id)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(order.grand_total_minor, 1_900);
    assert_eq!(order.applied_discount_paise, Some(100));
}

/// A 10%-off coupon for the given accounts.
async fn audience_coupon(
    db: &DatabaseConnection,
    code: &str,
    first_order_only: bool,
    min_delivered_orders: Option<i32>,
) -> i64 {
    let txn = db.begin().await.unwrap();
    let id = core_operations::handlers::coupons::create_coupon(
        &txn,
        Request::new(CreateCouponRequest {
            code: code.into(),
            discount_type: "percentage".into(),
            discount_value: 10,
            min_order_value_paise: None,
            max_discount_paise: None,
            usage_limit: None,
            max_uses_per_customer: None,
            first_order_only,
            min_delivered_orders,
            starts_at: (Utc::now() - Duration::hours(1)).to_rfc3339(),
            ends_at: None,
        }),
    )
    .await
    .unwrap()
    .into_inner()
    .items[0]
        .coupon_id;
    txn.commit().await.unwrap();
    id
}

async fn offered(db: &DatabaseConnection, user: i64, code: &str) -> bool {
    let txn = db.begin().await.unwrap();
    core_operations::handlers::coupons::list_active_coupons(
        &txn,
        Request::new(proto::proto::core::ListActiveCouponsRequest {
            user_id: Some(user),
        }),
    )
    .await
    .unwrap()
    .into_inner()
    .items
    .iter()
    .any(|c| c.code == code)
}

/// "OK", or the reason the customer sees after tapping Apply.
async fn apply_reason(db: &DatabaseConnection, user: i64, code: &str) -> String {
    let txn = db.begin().await.unwrap();
    core_operations::handlers::coupons::validate_coupon(
        &txn,
        Request::new(proto::proto::core::ValidateCouponRequest {
            code: code.into(),
            order_amount_paise: 1_000,
            user_id: Some(user),
        }),
    )
    .await
    .unwrap()
    .into_inner()
    .items[0]
        .reason
        .clone()
}

async fn discount_of(db: &DatabaseConnection, order: i64) -> i64 {
    count(
        db,
        "SELECT CAST(COALESCE(applied_discount_paise, 0) AS SIGNED) AS n FROM Orders WHERE OrderID = ?",
        order,
    )
    .await
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn first_order_coupon_works_once_and_again_after_a_cancelled_order() {
    use core_operations::procedures::orders::estimate_checkout_shipping;
    use proto::proto::core::EstimateCheckoutShippingRequest;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, variant) = checkout_fixture(&db).await;
    let user = payload.user_id;
    let code = format!("FIRST{user}");
    audience_coupon(&db, &code, true, None).await;
    payload.coupon_code = Some(code.clone());

    assert!(offered(&db, user, &code).await);
    assert_eq!(apply_reason(&db, user, &code).await, "OK");
    let first = held_order_for(&db, payload.clone(), variant).await;
    assert_eq!(discount_of(&db, first.order).await, 100);

    // Unpaid but still held: refused everywhere, with the way out.
    assert!(!offered(&db, user, &code).await);
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("waiting for payment"));
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let estimate = estimate_checkout_shipping(
        &db,
        Request::new(EstimateCheckoutShippingRequest {
            shipping_address_id: payload.shipping_address_id,
            user_id: user,
            coupon_code: Some(code.clone()),
            selected_cart_ids: payload.selected_cart_ids.clone(),
        }),
    )
    .await
    .unwrap()
    .into_inner();
    assert!(estimate.note.unwrap().contains("only for your first order"));
    let second = checkout(&db, payload.clone(), &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert!(second.message().contains("only for your first order"));

    // Expired and cancelled orders do not count, so the coupon comes back.
    hold_ended(&db, first.order, 1).await;
    run_expiry(&db).await;
    assert_eq!(order_status(&db, first.order).await, "cancelled");
    assert!(offered(&db, user, &code).await);
    assert_eq!(apply_reason(&db, user, &code).await, "OK");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn first_order_coupon_discounts_only_one_of_two_checkouts_at_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut one, _) = checkout_fixture(&db).await;
    let user = one.user_id;
    let code = format!("RACE{user}");
    audience_coupon(&db, &code, true, None).await;
    one.coupon_code = Some(code);
    let txn = db.begin().await.unwrap();
    let other = seed_variant(&txn, &uuid::Uuid::new_v4().simple().to_string(), 1000, 5).await;
    txn.commit().await.unwrap();
    let mut two = one.clone();
    two.selected_cart_ids = vec![add_to_bag(&db, user, other, 1).await];

    let keys = [uuid::Uuid::new_v4(), uuid::Uuid::new_v4()].map(|k| k.to_string());
    let (a, b) = tokio::join!(checkout(&db, one, &keys[0]), checkout(&db, two, &keys[1]));
    // The other is refused with the reason, never placed at full price.
    let mut total = 0;
    for result in [a, b] {
        match result {
            Ok(order) => total += discount_of(&db, order).await,
            Err(e) => assert!(e.message().contains("only for your first order"), "{e}"),
        }
    }
    assert_eq!(total, 100, "exactly one order may get the discount");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn loyalty_coupon_counts_delivered_orders_not_items() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, variant) = checkout_fixture(&db).await;
    let user = payload.user_id;
    let code = format!("LOYAL{user}");
    audience_coupon(&db, &code, false, Some(2)).await;
    let txn = db.begin().await.unwrap();
    ensure_order_status_row(&txn, "delivered").await;
    ensure_order_status_row(&txn, "refunded").await;
    let other = seed_variant(&txn, &uuid::Uuid::new_v4().simple().to_string(), 1000, 5).await;
    txn.commit().await.unwrap();

    // One order with two items, one of them cancelled, delivered by the courier: one order.
    payload
        .selected_cart_ids
        .push(add_to_bag(&db, user, other, 1).await);
    let first = held_order_for(&db, payload.clone(), variant).await.order;
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("You have 0 so far"));
    run_sql(
        &db,
        "UPDATE Orders SET fulfillment_status = 'delivered' WHERE OrderID = ?",
        vec![first.into()],
    )
    .await;
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("You have 1 so far"));
    run_sql(
        &db,
        "UPDATE OrderDetails SET item_status = 'cancelled' WHERE OrderID = ? AND VariantID = ?",
        vec![first.into(), other.into()],
    )
    .await;
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("You have 1 so far"));
    assert!(!offered(&db, user, &code).await);

    // Marked delivered by the admin: only the main status changes.
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let second = checkout(&db, payload.clone(), &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let set_status = "UPDATE Orders SET StatusID = (SELECT StatusID FROM OrderStatus WHERE StatusName = ?) WHERE OrderID = ?";
    run_sql(&db, set_status, vec!["delivered".into(), second.into()]).await;
    assert_eq!(apply_reason(&db, user, &code).await, "OK");
    assert!(offered(&db, user, &code).await);

    payload.coupon_code = Some(code.clone());
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let third = checkout(&db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    assert_eq!(discount_of(&db, third).await, 100);

    // Refunded in full, or every item cancelled: no longer counts.
    run_sql(&db, set_status, vec!["refunded".into(), second.into()]).await;
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("You have 1 so far"));
    run_sql(
        &db,
        "UPDATE OrderDetails SET item_status = 'cancelled' WHERE OrderID = ?",
        vec![first.into()],
    )
    .await;
    assert!(apply_reason(&db, user, &code)
        .await
        .contains("You have 0 so far"));
}

const COUPON_USED: &str =
    "SELECT CAST(usage_count AS SIGNED) AS n FROM Coupons WHERE coupon_id = ?";

async fn pay(db: &DatabaseConnection, order: i64) {
    let txn = db.begin().await.unwrap();
    core_operations::handlers::payment_intents::finalize_order_paid(
        &txn, order, "verify", "customer", "paid",
    )
    .await
    .unwrap();
    txn.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn cash_on_delivery_orders_cannot_use_a_coupon() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, variant) = checkout_fixture(&db).await;
    let user = payload.user_id;
    let code = format!("COD{user}");
    let coupon = audience_coupon(&db, &code, false, None).await;
    payload.coupon_code = Some(code);
    payload.payment_mode = Some("cod".into());

    let err = checkout(&db, payload.clone(), &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    assert_eq!(err.code(), tonic::Code::FailedPrecondition);
    assert!(err.message().contains("online payment only"), "{err}");
    assert_eq!(order_count(&db, user).await, 0);
    assert_eq!(stock(&db, variant).await, 5);

    // The same bag goes through with cash and no coupon, at full price.
    payload.coupon_code = None;
    let order = checkout(&db, payload, &uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    assert_eq!(discount_of(&db, order).await, 0);
    assert_eq!(count(&db, COUPON_USED, coupon).await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn cancelling_the_whole_order_gives_the_coupon_use_back() {
    use core_operations::handlers::coupons::release_coupon_use;
    use core_operations::handlers::orders::cancel_order_items;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let (mut payload, variant) = checkout_fixture(&db).await;
    let user = payload.user_id;
    let code = format!("BACK{user}");
    let coupon = audience_coupon(&db, &code, false, None).await;
    run_sql(
        &db,
        "UPDATE Coupons SET max_uses_per_customer = 1, usage_limit = 1 WHERE coupon_id = ?",
        vec![coupon.into()],
    )
    .await;
    let txn = db.begin().await.unwrap();
    let other = seed_variant(&txn, &uuid::Uuid::new_v4().simple().to_string(), 1000, 5).await;
    txn.commit().await.unwrap();
    payload
        .selected_cart_ids
        .push(add_to_bag(&db, user, other, 1).await);
    payload.coupon_code = Some(code.clone());

    let order = held_order_for(&db, payload.clone(), variant).await.order;
    assert_eq!(count(&db, COUPON_USED, coupon).await, 0, "not paid yet");
    pay(&db, order).await;
    assert_eq!(count(&db, COUPON_USED, coupon).await, 1);
    assert!(!offered(&db, user, &code).await);

    // Cancelled one item at a time: the use comes back only with the last one.
    let details = "SELECT CAST(OrderDetailID AS SIGNED) AS n FROM OrderDetails WHERE OrderID = ? AND item_status = 'active' ORDER BY OrderDetailID LIMIT 1";
    for used_after in [1, 0] {
        let item = count(&db, details, order).await;
        let txn = db.begin().await.unwrap();
        cancel_order_items(
            &txn,
            Request::new(proto::proto::core::CancelOrderItemsRequest {
                order_id: order,
                order_detail_ids: vec![item],
                acting_user_id: Some(user),
            }),
        )
        .await
        .unwrap();
        txn.commit().await.unwrap();
        assert_eq!(count(&db, COUPON_USED, coupon).await, used_after);
    }
    assert_eq!(order_status(&db, order).await, "cancelled");
    assert_eq!(apply_reason(&db, user, &code).await, "OK");

    // The use really is usable again, and giving back the old order's use again changes nothing.
    payload.selected_cart_ids = vec![add_to_bag(&db, user, variant, 1).await];
    let again = held_order_for(&db, payload, variant).await.order;
    assert_eq!(discount_of(&db, again).await, 100);
    pay(&db, again).await;
    let txn = db.begin().await.unwrap();
    release_coupon_use(&txn, order).await.unwrap();
    txn.commit().await.unwrap();
    assert_eq!(count(&db, COUPON_USED, coupon).await, 1);

    // Cancelled by the shop.
    cancel(&db, again, None).await.unwrap();
    assert_eq!(count(&db, COUPON_USED, coupon).await, 0);
}

async fn courier_webhook(db: &DatabaseConnection, awb: &str, status_id: i32, label: &str) {
    let response = ingest(
        db,
        IngestWebhookRequest {
            provider: "shiprocket".into(),
            event_type: "shiprocket.update".into(),
            webhook_id: uuid::Uuid::new_v4().to_string(),
            payload_json: json!({"awb":awb,"shipment_status_id":status_id,"shipment_status":label})
                .to_string(),
            signature_verified: true,
            provider_event_id: None,
            raw_signature: Some(WEBHOOK_SECRET.into()),
        },
    )
    .await
    .unwrap();
    assert_event_processed(response);
}

/// The courier reports on a paid order with a coupon. Returns how many uses are still counted.
async fn uses_after_courier_status(db: &DatabaseConnection, status_id: i32, label: &str) -> i64 {
    let (mut payload, variant) = checkout_fixture(db).await;
    let code = format!("SHIP{}", payload.user_id);
    let coupon = audience_coupon(db, &code, false, None).await;
    payload.coupon_code = Some(code);
    let order = held_order_for(db, payload, variant).await.order;
    pay(db, order).await;
    let awb = format!("AWB{}", uuid::Uuid::new_v4().simple());
    run_sql(
        db,
        "INSERT INTO Shipments (order_id, awb_code) VALUES (?, ?)",
        vec![order.into(), awb.clone().into()],
    )
    .await;
    if status_id == 8 {
        // The customer cancelled, and we are waiting for the courier to confirm.
        let txn = db.begin().await.unwrap();
        ensure_order_status_row(&txn, "cancel_pending_logistics").await;
        txn.commit().await.unwrap();
        run_sql(
            db,
            "UPDATE Orders SET StatusID = (SELECT StatusID FROM OrderStatus WHERE StatusName = 'cancel_pending_logistics') WHERE OrderID = ?",
            vec![order.into()],
        )
        .await;
    }
    courier_webhook(db, &awb, status_id, label).await;
    assert_eq!(order_status(db, order).await, "cancelled");
    count(db, COUPON_USED, coupon).await
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn refused_parcels_keep_the_coupon_use_but_cancelled_shipments_return_it() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    assert_eq!(uses_after_courier_status(&db, 10, "RTO Delivered").await, 1);
    assert_eq!(uses_after_courier_status(&db, 8, "Cancelled").await, 0);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn coupon_limits_and_end_date_can_be_changed_and_cleared() {
    use core_operations::handlers::coupons::update_coupon;
    use proto::proto::core::UpdateCouponRequest;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let code = format!("EDIT{}", uuid::Uuid::new_v4().simple());
    let coupon_id = audience_coupon(&db, &code, false, None).await;
    let txn = db.begin().await.unwrap();
    let base = UpdateCouponRequest {
        coupon_id,
        ..Default::default()
    };
    let later = (Utc::now() + Duration::days(3)).to_rfc3339();

    let set = UpdateCouponRequest {
        usage_limit: Some(100),
        max_uses_per_customer: Some(1),
        ends_at: Some(later),
        ..base.clone()
    };
    let row = update_coupon(&txn, Request::new(set)).await.unwrap();
    let row = &row.into_inner().items[0];
    assert_eq!(
        (row.usage_limit, row.max_uses_per_customer),
        (Some(100), Some(1))
    );
    assert!(row.ends_at.is_some());

    // Switching it off leaves the limits alone.
    let off = UpdateCouponRequest {
        status: Some("inactive".into()),
        ..base.clone()
    };
    let row = update_coupon(&txn, Request::new(off)).await.unwrap();
    let row = &row.into_inner().items[0];
    assert_eq!(
        (row.usage_limit, row.max_uses_per_customer),
        (Some(100), Some(1))
    );

    let clear = UpdateCouponRequest {
        usage_limit: Some(0),
        max_uses_per_customer: Some(0),
        ends_at: Some(String::new()),
        ..base.clone()
    };
    let row = update_coupon(&txn, Request::new(clear)).await.unwrap();
    let row = &row.into_inner().items[0];
    assert_eq!((row.usage_limit, row.max_uses_per_customer), (None, None));
    assert!(row.ends_at.is_none());

    for bad in [
        UpdateCouponRequest {
            usage_limit: Some(-1),
            ..base.clone()
        },
        UpdateCouponRequest {
            ends_at: Some((Utc::now() - Duration::days(9)).to_rfc3339()),
            ..base.clone()
        },
    ] {
        let err = update_coupon(&txn, Request::new(bad)).await.unwrap_err();
        assert_eq!(err.code(), tonic::Code::InvalidArgument);
    }
}
