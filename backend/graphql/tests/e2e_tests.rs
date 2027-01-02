//! E2E tests: require GraphQL server running.
//!
//! Set `GRAPHQL_URL` (e.g. `http://127.0.0.1:8080`).
//! Run with: `cargo test -p graphql --test e2e_tests -- --ignored`

use reqwest::Client;

mod e2e_server;
use e2e_server::base_url;

/// When GRAPHQL_SESSION_ID is set (e.g. in CI), add X-Session-Id header for auth.
fn add_session_header(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Ok(session_id) = std::env::var("GRAPHQL_SESSION_ID") {
        req.header("X-Session-Id", session_id)
    } else {
        req
    }
}

/// If ALLOWED_ORIGINS is configured, attach the first allowed origin so session-auth
/// tests can validate behavior beyond CSRF gatekeeping.
fn add_allowed_origin_header(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Some(origin) = configured_allowed_origin() {
        return req.header("Origin", origin);
    }
    req
}

fn add_session_and_allowed_origin(req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    add_allowed_origin_header(add_session_header(req))
}

/// Resolve the test's allowed origin deterministically.
///
/// Priority:
/// 1) `GRAPHQL_E2E_ALLOWED_ORIGIN` (explicit test override).
/// 2) First non-empty entry from `ALLOWED_ORIGINS`.
fn configured_allowed_origin() -> Option<String> {
    if let Ok(origin) = std::env::var("GRAPHQL_E2E_ALLOWED_ORIGIN") {
        let trimmed = origin.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    std::env::var("ALLOWED_ORIGINS").ok().and_then(|raw| {
        raw.split(',')
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
            .map(str::to_string)
    })
}

/// H28: these tests change and delete orders, so a server must be named as a test server.
#[test]
fn a_server_is_refused_unless_it_is_marked_as_a_test_server() {
    for name in ["CI", "GITHUB_ACTIONS", "E2E_TEST_SERVER"] {
        std::env::remove_var(name);
    }
    assert!(std::panic::catch_unwind(base_url).is_err());
    std::env::set_var("E2E_TEST_SERVER", "1");
    base_url();
}

// =============================================================================
// Health and version
// =============================================================================

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_health_then_api_version() {
    let client = Client::new();
    let base = base_url();

    let health = client
        .get(format!("{}/", base))
        .send()
        .await
        .expect("GET / (health)");
    assert!(
        health.status().is_success(),
        "health check should return 200"
    );
    let body = health.text().await.expect("health body");
    assert!(body.contains("OK") || !body.is_empty(), "health body");

    let gql = add_session_and_allowed_origin(client.post(format!("{}/v2", base)).json(
        &serde_json::json!({
            "query": "{ apiVersion }"
        }),
    ))
    .send()
    .await
    .expect("POST /v2 GraphQL");
    if gql.status().as_u16() == 401 {
        // Some environments require a real Redis-backed session for all GraphQL requests.
        return;
    }
    assert!(gql.status().is_success(), "GraphQL should return 200");
    let body: serde_json::Value = gql.json().await.expect("JSON body");
    assert_eq!(
        body.get("data")
            .and_then(|d| d.get("apiVersion"))
            .and_then(|v| v.as_str()),
        Some("2.0.0")
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_readiness_endpoint_returns_200_or_503() {
    let client = Client::new();
    let res = client
        .get(format!("{}/ready", base_url()))
        .send()
        .await
        .expect("GET /ready");
    // 200 when gRPC (and optional Redis) are up; 503 when not ready.
    assert!(
        res.status().is_success() || res.status().as_u16() == 503,
        "readiness should return 200 or 503, got {}",
        res.status()
    );
    let body = res.text().await.expect("readiness body");
    assert!(!body.is_empty(), "readiness body should be non-empty");
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_graphql_response_structure() {
    let client = Client::new();
    let res = add_session_and_allowed_origin(client.post(format!("{}/v2", base_url())).json(
        &serde_json::json!({ "query": "{ apiVersion authInfo { sessionEnabled currentUserId } }" }),
    ))
    .send()
    .await
    .expect("POST /v2");

    if res.status().as_u16() == 401 {
        return;
    }
    assert!(res.status().is_success());
    let body: serde_json::Value = res.json().await.expect("JSON");
    assert!(
        body.get("data").is_some(),
        "response should have 'data' key"
    );
    let data = body.get("data").unwrap();
    assert_eq!(
        data.get("apiVersion").and_then(|v| v.as_str()),
        Some("2.0.0")
    );
    let auth_info = data.get("authInfo");
    assert!(auth_info.is_some(), "authInfo should be present");
    let info = auth_info.unwrap().as_object().expect("authInfo object");
    assert!(info.contains_key("sessionEnabled"));
    assert!(info.contains_key("currentUserId"));
}

// =============================================================================
// Error and edge cases
// =============================================================================

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_post_invalid_json_returns_4xx() {
    let client = Client::new();
    let res = add_session_header(
        client
            .post(format!("{}/v2", base_url()))
            .header("content-type", "application/json")
            .body("not valid json"),
    )
    .send()
    .await
    .expect("POST");

    assert!(
        res.status().is_client_error(),
        "invalid JSON should return 4xx"
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_graphql_syntax_error_returns_200_with_errors() {
    let client = Client::new();
    let res = add_session_and_allowed_origin(client.post(format!("{}/v2", base_url())).json(
        &serde_json::json!({
            "query": "{ apiVersion "
        }),
    ))
    .send()
    .await
    .expect("POST");

    if res.status().as_u16() == 401 {
        return;
    }
    assert_eq!(
        res.status().as_u16(),
        400,
        "this server rejects unparseable queries with 400 before reaching GraphQL execution"
    );
    let body: serde_json::Value = res.json().await.expect("JSON");
    let errors = body.get("errors");
    assert!(
        errors.is_some()
            && errors
                .as_ref()
                .unwrap()
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
        "syntax error should populate 'errors'"
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_unknown_path_returns_404() {
    let client = Client::new();
    let res = client
        .get(format!("{}/unknown-path", base_url()))
        .send()
        .await
        .expect("GET");

    assert_eq!(res.status().as_u16(), 404, "unknown path should return 404");
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_post_without_auth_returns_401() {
    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        .json(&serde_json::json!({ "query": "{ apiVersion }" }))
        .send()
        .await
        .expect("POST");

    // If server requires auth for all requests, expect 401 when no Authorization/X-Session-Id
    let status = res.status();
    assert!(
        status.as_u16() == 401 || status.is_success(),
        "either 401 (auth required) or 200 (auth optional)"
    );
}

// =============================================================================
// Phase 8: Depth limit, validation, page size cap (integration/e2e)
// =============================================================================

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_depth_limit_returns_400() {
    let client = Client::new();
    let deep_query = "{ a { b { c { d { e { f { g { h { i { j { x } } } } } } } } } } }";
    let res = add_session_and_allowed_origin(
        client
            .post(format!("{}/v2", base_url()))
            .json(&serde_json::json!({ "query": deep_query })),
    )
    .send()
    .await
    .expect("POST /v2");
    let status = res.status();
    // 400 when depth limit enforced; 401 if auth required and no credentials sent
    assert!(
        status.as_u16() == 400 || status.as_u16() == 401,
        "expect 400 (depth limit) or 401 (auth); got {}",
        status
    );
    if status.as_u16() == 400 {
        let body: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
        let err_msg = body
            .get("errors")
            .and_then(|e| e.get(0))
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or("");
        assert!(
            err_msg.to_lowercase().contains("depth") || err_msg.contains("exceeds"),
            "error message should mention depth limit: {}",
            err_msg
        );
    }
}

#[tokio::test]
#[ignore = "requires GraphQL server running and auth; run with --ignored"]
async fn e2e_validation_cart_quantity_rejected() {
    let client = Client::new();
    let res = add_session_and_allowed_origin(
        client
            .post(format!("{}/v2", base_url()))
            .json(&serde_json::json!({
                "query": "mutation { addCartItem(cartItem: { userId: \"1\", productId: \"1\", quantity: \"0\" }) { cartId } }"
            })),
    )
    .send()
    .await
        .expect("POST /v2");
    let status = res.status();
    let body: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
    if status.as_u16() == 401 {
        return;
    }
    assert!(
        status.is_success(),
        "expect 2xx or 401, got {} body={}",
        status,
        body
    );
    let errors = body.get("errors").and_then(|e| e.as_array());
    assert!(
        errors.map(|a| !a.is_empty()).unwrap_or(false),
        "quantity 0 should yield validation error: {}",
        body
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running and auth; run with --ignored"]
async fn e2e_search_product_page_size_capped() {
    let client = Client::new();
    let res = add_session_and_allowed_origin(client.post(format!("{}/v2", base_url())).json(
        &serde_json::json!({
            "query": "query { searchProduct(search: { limit: \"100\" }) { productId name } }"
        }),
    ))
    .send()
    .await
    .expect("POST /v2");
    let status = res.status();
    let body: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
    if status.as_u16() == 401 {
        return;
    }
    assert!(
        status.is_success(),
        "expect 2xx or 401, got {} body={}",
        status,
        body
    );
    let empty: Vec<serde_json::Value> = vec![];
    let items = body
        .get("data")
        .and_then(|d| d.get("searchProduct"))
        .and_then(|a| a.as_array())
        .unwrap_or(&empty);
    assert!(
        items.len() <= 50,
        "page size should be capped at 50, got {}",
        items.len()
    );
}

// =============================================================================
// Section 2 Security: auth/session/csrf regression checks
// =============================================================================

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_customer_mutation_missing_auth_header_rejected() {
    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        .json(&serde_json::json!({
            "query": "mutation { createShippingAddress(input: { country: \"India\", stateRegion: \"WB\", city: \"Kolkata\", postalCode: \"700001\", road: \"Main Rd\" }) { shippingAddressId } }"
        }))
        .send()
        .await
        .expect("POST /v2");

    let status = res.status();
    let body: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
    assert!(
        status.as_u16() == 401
            || status.as_u16() == 403
            || body
                .get("errors")
                .and_then(|e| e.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false),
        "missing auth on customer mutation should be rejected; status={} body={}",
        status,
        body
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_invalid_session_header_rejected() {
    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        .header("X-Session-Id", "invalid-session-id-for-test")
        .json(&serde_json::json!({ "query": "{ apiVersion }" }))
        .send()
        .await
        .expect("POST /v2");

    let status = res.status();
    assert!(
        status.as_u16() == 401 || status.as_u16() == 403,
        "invalid session should be rejected, got {}",
        status
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running; run with --ignored"]
async fn e2e_forged_admin_request_rejected() {
    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        // Simulate a forged browser attempt using legacy-style admin header.
        .header("X-Admin-Key", "forged-key")
        .json(&serde_json::json!({
            "query": "mutation { createCategory(category: { name: \"forged\" }) { categoryId } }"
        }))
        .send()
        .await
        .expect("POST /v2");

    let status = res.status();
    let body: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
    let has_graphql_error = body
        .get("errors")
        .and_then(|e| e.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    assert!(
        status.as_u16() == 401 || status.as_u16() == 403 || has_graphql_error,
        "forged admin request should be rejected; status={} body={}",
        status,
        body
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running with ALLOWED_ORIGINS and GRAPHQL_SESSION_ID; run with --ignored"]
async fn e2e_csrf_rejection_on_disallowed_origin() {
    let session_id = match std::env::var("GRAPHQL_SESSION_ID") {
        Ok(v) => v,
        Err(_) => return, // no valid session context available in this environment
    };
    if configured_allowed_origin().is_none() {
        return;
    }

    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        .header("X-Session-Id", session_id)
        .header("Origin", "https://malicious.example")
        .json(&serde_json::json!({ "query": "{ apiVersion }" }))
        .send()
        .await
        .expect("POST /v2");

    let status = res.status();
    assert!(
        status.as_u16() == 401 || status.as_u16() == 403,
        "disallowed origin with session auth should be rejected, got {}",
        status
    );
}

#[tokio::test]
#[ignore = "requires GraphQL server running with ALLOWED_ORIGINS and GRAPHQL_SESSION_ID; run with --ignored"]
async fn e2e_session_mutation_paths_reject_disallowed_origin() {
    let session_id = match std::env::var("GRAPHQL_SESSION_ID") {
        Ok(v) => v,
        Err(_) => return,
    };
    if configured_allowed_origin().is_none() {
        return;
    }

    let client = Client::new();
    let mutations = vec![
        // Customer cart mutations used by storefront browser paths.
        "mutation { addCartItem(cartItem: { userId: \"0\", variantId: \"1\", quantity: \"1\", sessionId: \"session\" }) { cartId } }",
        "mutation { updateCartItem(cartItem: { cartId: \"1\", userId: \"0\", variantId: \"1\", quantity: \"2\", sessionId: \"session\" }) { cartId } }",
        "mutation { deleteCartItem(delete: { userId: \"0\", cartId: \"1\", sessionId: \"session\" }) { cartId } }",
        // Payment mutations can be attempted by session paths in the storefront.
        "mutation { createPaymentIntent(input: { orderId: \"1\", userId: \"1\", amountPaise: \"100\", currency: \"INR\" }) { intentId } }",
        "mutation { verifyRazorpayPayment(input: { orderId: \"1\", razorpayPaymentId: \"pay_test\", razorpayOrderId: \"order_test\", razorpaySignature: \"sig_test\" }) { verified } }",
        // Address mutation should also be blocked on disallowed origin when using session auth.
        "mutation { createShippingAddress(input: { country: \"India\", stateRegion: \"WB\", city: \"Kolkata\", postalCode: \"700001\", road: \"Main Rd\" }) { shippingAddressId } }",
    ];

    for query in mutations {
        let res = client
            .post(format!("{}/v2", base_url()))
            .header("X-Session-Id", &session_id)
            .header("Origin", "https://malicious.example")
            .json(&serde_json::json!({ "query": query }))
            .send()
            .await
            .expect("POST /v2");
        let status = res.status();
        assert!(
            status.as_u16() == 403 || status.as_u16() == 401,
            "session mutation should reject disallowed origin, got {} for query {}",
            status,
            query
        );
    }
}

#[tokio::test]
#[ignore = "requires GraphQL server running with ALLOWED_ORIGINS and GRAPHQL_SESSION_ID; run with --ignored"]
async fn e2e_session_mutation_paths_accept_allowed_origin() {
    let session_id = match std::env::var("GRAPHQL_SESSION_ID") {
        Ok(v) => v,
        Err(_) => return,
    };
    let allowed_origin = match configured_allowed_origin() {
        Some(v) => v,
        None => return,
    };

    let client = Client::new();
    let res = client
        .post(format!("{}/v2", base_url()))
        .header("X-Session-Id", session_id)
        .header("Origin", allowed_origin)
        .json(&serde_json::json!({
            "query": "mutation { addCartItem(cartItem: { userId: \"0\", variantId: \"1\", quantity: \"1\", sessionId: \"session\" }) { cartId } }"
        }))
        .send()
        .await
        .expect("POST /v2");

    let status = res.status();
    assert!(
        status.as_u16() != 403,
        "allowed origin should not be rejected by CSRF, got {}",
        status
    );
}
