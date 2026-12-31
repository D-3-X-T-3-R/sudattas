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
    let (_, errors) = juniper::execute(
        query,
        None,
        &schema(),
        &juniper::Variables::new(),
        &context(auth),
    )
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
