use graphql::{schema, Context, JWKSet};

#[tokio::test]
async fn honeypot_discards_signup_without_contacting_storage() {
    let context = Context {
        jwks: JWKSet { keys: vec![] },
        redis_url: None,
        auth: None,
        request_id: None,
        idempotency_key: None,
        client_action: None,
        guest_session_id: None,
        jwt_subject: None,
        admin_authorized: None,
        admin_resolution_source: None,
        account_status: None,
    };
    let (data, errors) = juniper::execute(
        r#"mutation { subscribeNewsletter(email: "invalid", website: "bot-filled") }"#,
        None,
        &schema(),
        &juniper::Variables::new(),
        &context,
    )
    .await
    .unwrap();
    assert!(errors.is_empty());
    assert_eq!(
        serde_json::to_value(data).unwrap()["subscribeNewsletter"],
        true
    );
}
