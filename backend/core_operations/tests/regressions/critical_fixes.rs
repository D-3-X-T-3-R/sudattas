//! Database-backed proofs for the Critical findings of the backend audit.
use super::*;
use core_operations::MyGRPCServices;
use graphql::{AuthSource, Context, JWKSet};
use proto::proto::core::grpc_services_server::GrpcServicesServer;

/// A 21-digit id in the shape Google issues; it does not fit in an i64.
fn google_sub() -> String {
    format!("1{:020}", uuid::Uuid::new_v4().as_u128() % 10u128.pow(20))
}

fn google_user(username: &str, email: &str, sub: &str) -> CreateUserRequest {
    CreateUserRequest {
        username: username.into(),
        email: email.into(),
        full_name: Some(username.into()),
        auth_provider: "google".into(),
        google_sub: Some(sub.into()),
        ..Default::default()
    }
}

async fn create_google_user(
    db: &DatabaseConnection,
    request: CreateUserRequest,
) -> Result<proto::proto::core::UserResponse, tonic::Status> {
    let txn = db.begin().await.unwrap();
    let created =
        core_operations::handlers::users::create_user(&txn, Request::new(request)).await?;
    txn.commit().await.unwrap();
    Ok(created.into_inner().items.remove(0))
}

/// Runs the real core service on a loopback port and points the gateway client at it.
async fn start_core(env: &mut Env) -> tokio::task::JoinHandle<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    env.set(
        "GRPC_URL",
        format!("http://{}", listener.local_addr().unwrap()),
    );
    let mut service = MyGRPCServices::default();
    service.init(Arc::new(isolated_db().await)).await.unwrap();
    let incoming =
        tonic::transport::server::TcpIncoming::from_listener(listener, true, None).unwrap();
    tokio::spawn(async move {
        tonic::transport::Server::builder()
            .add_service(GrpcServicesServer::new(service))
            .serve_with_incoming(incoming)
            .await
            .unwrap();
    })
}

/// The order ids `searchOrder` returns, or the first error message.
async fn visible_orders(caller_id: &str, sub: &str) -> Result<Vec<String>, String> {
    let context = Context {
        jwks: JWKSet { keys: vec![] },
        redis_url: None,
        auth: Some(AuthSource::Jwt(caller_id.into())),
        request_id: None,
        idempotency_key: None,
        client_action: None,
        guest_session_id: None,
        jwt_subject: Some(sub.into()),
        admin_authorized: Some(false),
        admin_resolution_source: None,
        account_status: None,
    };
    let (data, errors) = juniper::execute(
        r#"{ searchOrder(search: { userId: "" }) { orderId } }"#,
        None,
        &graphql::schema(),
        &juniper::Variables::new(),
        &context,
    )
    .await
    .unwrap();
    if let Some(error) = errors.first() {
        return Err(error.error().message().to_string());
    }
    let data = serde_json::to_value(data).unwrap();
    Ok(data["searchOrder"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["orderId"].as_str().unwrap().to_string())
        .collect())
}

#[tokio::test]
#[ignore = "requires isolated migrated MySQL and explicit opt-in"]
async fn c1_google_customer_sees_only_their_own_orders() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let mut env = Env::new();
    let core = start_core(&mut env).await;

    let txn = db.begin().await.unwrap();
    let tag = format!("c1_{}", uuid::Uuid::new_v4().simple());
    let victim = seed_user(&txn, &tag).await;
    let variant = seed_variant(&txn, &tag, 1000, 5).await;
    seed_order_with_line(&txn, &tag, victim, variant, 1, None).await;
    txn.commit().await.unwrap();

    let sub = google_sub();
    let customer = create_google_user(&db, google_user(&tag, &format!("{tag}@g.invalid"), &sub))
        .await
        .unwrap();
    let txn = db.begin().await.unwrap();
    let (own_order, _) = seed_order_with_line(&txn, &tag, customer.user_id, variant, 1, None).await;
    txn.commit().await.unwrap();

    // The raw Google id must never widen the search to other customers' orders.
    let raw = visible_orders(&sub, &sub).await;
    assert!(raw.is_err(), "raw Google id returned orders: {raw:?}");

    // The auth gate swaps it for the customer number, which sees exactly one order.
    let resolved = graphql::query_handler::admin_roles::resolve_admin_from_db(&sub, None)
        .await
        .unwrap();
    assert_eq!(resolved.user_id, Some(customer.user_id));
    assert_eq!(
        visible_orders(&customer.user_id.to_string(), &sub).await,
        Ok(vec![own_order.to_string()])
    );
    core.abort();
}

#[tokio::test]
#[ignore = "requires isolated migrated MySQL and explicit opt-in"]
async fn c2_google_signup_never_returns_an_account_with_another_google_id() {
    let db = isolated_db().await;
    let tag = format!("c2_{}", uuid::Uuid::new_v4().simple());
    let email = format!("{tag}@g.invalid");
    let phone = format!("+91{:010}", uuid::Uuid::new_v4().as_u128() % 10_000_000_000);
    let sub = google_sub();
    let mut original = google_user(&tag, &email, &sub);
    original.phone = Some(phone.clone());
    let owner = create_google_user(&db, original.clone()).await.unwrap();

    let same_email = google_user(&format!("{tag}_b"), &email, &google_sub());
    let mut same_phone = google_user(&format!("{tag}_c"), &format!("c{email}"), &google_sub());
    same_phone.phone = Some(phone);
    for request in [same_email, same_phone] {
        let result = create_google_user(&db, request).await;
        assert_eq!(
            result.as_ref().map_err(|e| e.code()),
            Err(tonic::Code::AlreadyExists),
            "another Google id was handed this account: {result:?}"
        );
    }

    // Signing in again with the same Google id still returns the same account.
    let again = create_google_user(&db, original).await.unwrap();
    assert_eq!(again.user_id, owner.user_id);
}

#[tokio::test]
#[ignore = "requires isolated migrated MySQL and explicit opt-in"]
async fn c10_two_customers_with_the_same_google_name_can_both_sign_up() {
    let db = isolated_db().await;
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let name = format!("Priya Das {tag}");
    let first = google_user(&name, &format!("p1{tag}@g.invalid"), &google_sub());
    // The unique key ignores case, so this collides too.
    let second = google_user(
        &name.to_uppercase(),
        &format!("p2{tag}@g.invalid"),
        &google_sub(),
    );

    let first = create_google_user(&db, first).await.unwrap();
    let created = create_google_user(&db, second.clone()).await;
    let created = created.expect("second customer with the same name should be registered");
    assert_ne!(created.user_id, first.user_id);
    assert_eq!(created.email, second.email);
    assert_eq!(created.full_name, second.full_name);

    let again = create_google_user(&db, second).await.unwrap();
    assert_eq!(again.user_id, created.user_id);
}

#[tokio::test]
#[ignore = "requires isolated migrated MySQL and explicit opt-in"]
async fn c7_booking_a_cash_order_keeps_its_item_total() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let mut env = Env::new();
    env.set("FREE_SHIPPING_THRESHOLD_MINOR", "999999");

    let txn = db.begin().await.unwrap();
    let tag = format!("c7_{}", uuid::Uuid::new_v4().simple());
    let user = seed_user(&txn, &tag).await;
    let variant = seed_variant(&txn, &tag, 1000, 5).await;
    let (order, _) = seed_order_with_line(&txn, &tag, user, variant, 1, None).await;
    let confirmed = ensure_order_status_row(&txn, "confirmed").await.status_id;
    txn.commit().await.unwrap();
    run_sql(
        &db,
        "UPDATE Orders SET payment_method='cod', StatusID=?, earliest_booking_at='2020-01-01' WHERE OrderID=?",
        vec![confirmed.into(), order.into()],
    )
    .await;

    core_operations::handlers::shipments::book_order_after_validation(
        &db,
        order,
        Utc::now(),
        "regression_c7",
    )
    .await
    .unwrap();
    // Leave nothing for a later booking-worker test to pick up.
    run_sql(
        &db,
        "UPDATE Shipments SET logistics_status='cancelled' WHERE order_id=?",
        vec![order.into()],
    )
    .await;

    let saved = orders::Entity::find_by_id(order)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    let shipping = saved.shipping_charge_minor.unwrap();
    assert!(shipping > 0, "the fixture courier charges for delivery");
    assert_eq!(saved.items_total_minor_after_discount, Some(1_000));
    assert_eq!(saved.grand_total_minor, 1_000 + shipping);
}

/// Turns the fixture's single 1000 paise line into lines of 400 and 600.
pub(super) async fn split_into_two_lines(db: &DatabaseConnection, order: i64) -> (i64, i64) {
    use core_db_entities::entity::order_details;
    let txn = db.begin().await.unwrap();
    let variant = seed_variant(&txn, &format!("c6_{order}"), 600, 5).await;
    let first = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(order))
        .one(&txn)
        .await
        .unwrap()
        .unwrap();
    let mut second: order_details::ActiveModel = first.clone().into();
    second.order_detail_id = ActiveValue::NotSet;
    second.variant_id = ActiveValue::Set(variant);
    second.unit_price_minor = ActiveValue::Set(600);
    second.line_total_minor = ActiveValue::Set(600);
    let second = second.insert(&txn).await.unwrap();
    let first_id = first.order_detail_id;
    let mut first: order_details::ActiveModel = first.into();
    first.unit_price_minor = ActiveValue::Set(400);
    first.line_total_minor = ActiveValue::Set(400);
    first.update(&txn).await.unwrap();
    txn.commit().await.unwrap();
    (first_id, second.order_detail_id)
}

pub(super) async fn cancel_line_and_settle(db: &DatabaseConnection, order: i64, line: i64) {
    let txn = db.begin().await.unwrap();
    txn.execute_raw(Statement::from_sql_and_values(
        sea_orm::DbBackend::MySql,
        "UPDATE OrderDetails SET item_status='cancelled' WHERE OrderDetailID=?",
        [line.into()],
    ))
    .await
    .unwrap();
    core_operations::cancellation_saga::run_order_settlement(&txn, order)
        .await
        .unwrap();
    txn.commit().await.unwrap();
}

async fn refund_attempts(db: &DatabaseConnection, order: i64) -> Vec<(i64, String)> {
    use core_db_entities::entity::refund_attempts;
    refund_attempts::Entity::find()
        .filter(refund_attempts::Column::OrderId.eq(order))
        .all(db)
        .await
        .unwrap()
        .into_iter()
        .map(|a| (a.amount_sent_to_gateway_paise, a.status))
        .collect()
}

async fn settlement_status(db: &DatabaseConnection, order: i64) -> Option<String> {
    let order = orders::Entity::find_by_id(order).one(db).await.unwrap();
    order.unwrap().refund_settlement_status
}

#[tokio::test]
#[ignore = "exclusive isolated MySQL and explicit opt-in"]
async fn c6_item_cancelled_while_a_refund_is_pending_is_refunded_too() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let f = paid_fixture(&db).await;
    let (first, second) = split_into_two_lines(&db, f.order).await;

    cancel_line_and_settle(&db, f.order, first).await;
    provider.state.lock().unwrap().refund_pending = true;
    worker(&db).await;
    cancel_line_and_settle(&db, f.order, second).await;
    assert_eq!(
        refund_attempts(&db, f.order).await,
        [(400, "submitted".to_string())],
        "only one refund is open at a time"
    );

    // Razorpay confirms the first refund: the rest of the money must now be queued.
    let first_refund = refunds::Entity::find()
        .filter(refunds::Column::OrderId.eq(f.order))
        .one(&db)
        .await
        .unwrap()
        .unwrap()
        .gateway_refund_id;
    refund_event(&db, &f, &first_refund, 400, "processed").await;
    assert_eq!(
        refund_attempts(&db, f.order).await,
        [
            (400, "processed".to_string()),
            (600, "pending_external".to_string())
        ]
    );
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_pending")
    );

    provider.state.lock().unwrap().refund_pending = false;
    worker(&db).await;
    refund_totals(&db, &f, 2, 1000).await;
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_processed")
    );
    assert_eq!(provider.state.lock().unwrap().refunds.len(), 2);
}

#[tokio::test]
#[ignore = "isolated MySQL and explicit opt-in"]
async fn c6_a_finished_refund_that_covers_everything_queues_nothing() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await;
    let f = paid_fixture(&db).await;
    let (first, _) = split_into_two_lines(&db, f.order).await;
    cancel_line_and_settle(&db, f.order, first).await;
    worker(&db).await;
    assert_eq!(
        refund_attempts(&db, f.order).await,
        [(400, "processed".to_string())]
    );
    assert_eq!(
        settlement_status(&db, f.order).await.as_deref(),
        Some("refund_processed")
    );
}

/// A new shop's database has no saved settings yet; the service has to create them and start.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn first_start_on_a_new_database_saves_the_default_settings() {
    use core_db_entities::entity::app_settings;
    use core_operations::business_settings::{current, initialize, publish, SETTINGS_KEY};
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let _provider = Provider::start().await; // Sets the pickup details that `current` reads.
    let before = current();
    // Rolled back at the end, so the test database keeps its own settings.
    let txn = db.begin().await.unwrap();
    app_settings::Entity::delete_by_id(SETTINGS_KEY)
        .exec(&txn)
        .await
        .unwrap();
    let started = initialize(&txn).await;
    let saved = app_settings::Entity::find_by_id(SETTINGS_KEY)
        .one(&txn)
        .await
        .unwrap();
    txn.rollback().await.unwrap();
    publish(before);
    started.unwrap();
    assert!(saved.is_some());
}
