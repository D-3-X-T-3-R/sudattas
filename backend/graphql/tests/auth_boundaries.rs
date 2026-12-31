//! Who may call what at the gateway, without a core service or database.
//! `GRPC_URL` points at a closed port, so a request that gets past the checks
//! fails with a connection error instead of the refusal asserted here.

use graphql::{schema, AuthSource, Context, JWKSet};

const GOOGLE_SUB: &str = "107691503500061561234";

fn context(auth: AuthSource) -> Context {
    std::env::set_var("GRPC_URL", "http://127.0.0.1:1");
    std::env::set_var("GRPC_CONNECT_RETRIES", "0");
    Context {
        jwks: JWKSet { keys: vec![] },
        redis_url: None,
        auth: Some(auth),
        request_id: None,
        idempotency_key: None,
        client_action: None,
        guest_session_id: None,
        jwt_subject: Some(GOOGLE_SUB.to_string()),
        admin_authorized: Some(false),
        admin_resolution_source: None,
        account_status: None,
    }
}

async fn first_error(auth: AuthSource, query: &str) -> String {
    error_for(context(auth), query).await
}

async fn error_for(context: Context, query: &str) -> String {
    let (_, errors) =
        juniper::execute(query, None, &schema(), &juniper::Variables::new(), &context)
            .await
            .expect("query should be valid");
    errors
        .first()
        .expect("request should be refused")
        .error()
        .message()
        .to_string()
}

#[tokio::test]
async fn search_order_refuses_a_caller_id_that_is_not_a_customer_number() {
    let message = first_error(
        AuthSource::Jwt(GOOGLE_SUB.into()),
        r#"{ searchOrder(search: { userId: "" }) { orderId } }"#,
    )
    .await;
    assert_eq!(message, "Failed to parse user id");
}

#[tokio::test]
async fn search_order_refuses_an_unreadable_order_id() {
    let message = first_error(
        AuthSource::InternalCustomer("7".into()),
        r#"{ searchOrder(search: { userId: "7", orderId: "abc" }) { orderId } }"#,
    )
    .await;
    assert_eq!(message, "Failed to parse order id");
}

const CREATE_USER: &str = r#"mutation { createUser(input: {
    username: "x", email: "victim@example.invalid", authProvider: "google", googleSub: "invented"
}) { userId email phone } }"#;

#[tokio::test]
async fn customers_cannot_create_or_look_up_accounts() {
    for caller in [
        AuthSource::Jwt("7".into()),
        AuthSource::InternalCustomer("7".into()),
        AuthSource::Session("0".into()),
    ] {
        let message = first_error(caller.clone(), CREATE_USER).await;
        assert_eq!(
            message, "Admin or internal auth required for user onboarding",
            "caller {caller:?}"
        );
    }
}

#[tokio::test]
async fn storefront_server_may_still_register_customers() {
    let message = first_error(AuthSource::InternalService, CREATE_USER).await;
    assert!(
        message.contains("gRPC"),
        "should reach the core service, got: {message}"
    );
}

/// Whoever holds the internal secret can name any customer id, including an allowlisted one.
#[test]
fn internal_customer_login_never_grants_admin() {
    std::env::set_var("ADMIN_ALLOWED_USER_IDS", "1");
    std::env::remove_var("E2E_ALLOW_INTERNAL_CUSTOMER_ADMIN");
    let mut caller = context(AuthSource::InternalCustomer("1".into()));
    caller.admin_authorized = None;
    assert!(!caller.is_admin());

    // The documented fallback for Google logins, used when the role lookup is down, remains.
    caller.auth = Some(AuthSource::Jwt("1".into()));
    assert!(caller.is_admin());
}

/// H1: core looked the shipment up by its id and ignored the order that was checked here.
#[tokio::test]
async fn customers_cannot_look_up_shipments_by_shipment_id() {
    let message = first_error(
        AuthSource::Jwt("7".into()),
        r#"{ getShipment(input: { orderId: "5", shipmentId: "1" }) { shipmentId } }"#,
    )
    .await;
    assert_eq!(message, "Customers can only look up shipments by order_id");
}

/// H2: an order id that could not be read used to mean "every order".
#[tokio::test]
async fn order_events_refuse_an_unreadable_order_id() {
    let mut admin = context(AuthSource::Jwt("1".into()));
    admin.admin_authorized = Some(true);
    for caller in [admin, context(AuthSource::Jwt("7".into()))] {
        let message = error_for(
            caller,
            r#"{ searchOrderEvents(orderId: "abc") { eventId } }"#,
        )
        .await;
        assert_eq!(message, "Failed to parse order id");
    }
}

#[tokio::test]
async fn customers_must_name_the_order_whose_events_they_read() {
    for query in [
        r#"{ searchOrderEvents(orderId: "") { eventId } }"#,
        r#"{ searchOrderEvents(orderId: " ") { eventId } }"#,
    ] {
        let message = first_error(AuthSource::Jwt("7".into()), query).await;
        assert_eq!(message, "Failed to parse order id", "{query}");
    }
}

/// H3: only some of the admin checks looked at the suspension.
#[test]
fn a_suspended_admin_is_no_longer_an_admin() {
    let mut caller = context(AuthSource::Jwt("7".into()));
    caller.admin_authorized = Some(true);
    assert!(caller.is_admin());
    for status in ["suspended", "inactive"] {
        caller.account_status = Some(status.into());
        assert!(!caller.is_admin(), "{status}");
    }
}

#[tokio::test]
async fn a_suspended_admin_cannot_create_another_admin() {
    let mut caller = context(AuthSource::Jwt("7".into()));
    caller.admin_authorized = Some(true);
    caller.account_status = Some("suspended".into());
    let message = error_for(caller, CREATE_USER).await;
    assert_eq!(
        message,
        "Admin or internal auth required for user onboarding"
    );
}

const READ_CART: &str = r#"{ getCartItems(userId: "9") { cartId } }"#;
const ADD_TO_CART: &str = r#"mutation { addCartItem(cartItem: {
    userId: "9", variantId: "1", quantity: "1"
}) { cartId } }"#;

/// H4: a deactivated account fell through to the branch that trusts the requested user id.
#[tokio::test]
async fn a_deactivated_customer_cannot_use_any_cart() {
    for query in [READ_CART, ADD_TO_CART] {
        let mut caller = context(AuthSource::Jwt("7".into()));
        caller.account_status = Some("inactive".into());
        let message = error_for(caller, query).await;
        assert!(message.contains("deactivated"), "{message}");
    }
}

#[tokio::test]
async fn only_the_storefront_server_may_name_the_cart_owner() {
    for query in [READ_CART, ADD_TO_CART] {
        let message = first_error(AuthSource::InternalService, query).await;
        assert!(message.contains("gRPC"), "{message}");

        let mut nobody = context(AuthSource::InternalService);
        nobody.auth = None;
        let message = error_for(nobody, query).await;
        assert_eq!(message, "Login or guest session required for cart access");
    }
}

/// H6: these routes are public, so an unlimited body lets anyone fill the memory.
#[tokio::test]
async fn phone_login_refuses_large_bodies() {
    use graphql::security::phone_otp::json_body;
    use warp::{http::StatusCode, Filter};

    let route = json_body::<serde_json::Value>().map(|_| "ok");
    let status = |phone: String| {
        let body = serde_json::json!({ "phone": phone });
        async move {
            let request = warp::test::request().method("POST").json(&body);
            request.reply(&route).await.status()
        }
    };
    assert_eq!(status("+919000000000".into()).await, StatusCode::OK);
    assert_eq!(
        status("9".repeat(5000)).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );

    let server = include_str!("../src/main.rs");
    assert!(
        !server.contains("warp::body::json"),
        "route without a limit"
    );
}
