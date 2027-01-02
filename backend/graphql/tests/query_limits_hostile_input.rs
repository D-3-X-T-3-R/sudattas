//! Small hostile queries must be refused quickly, not crash or stall the gateway.
//! Kept in its own program: the crash these guard against aborts the whole process.

mod core_stand_in;

use core_stand_in::{admin, ask, guest};
use graphql::graphql_limits::{
    analyze_query, check_query_complexity, check_query_depth, DEFAULT_MAX_QUERY_COMPLEXITY,
    DEFAULT_MAX_QUERY_DEPTH,
};
use std::time::Duration;

/// Same stack size as a tokio worker thread; fails if the work is not done in 5 seconds.
fn on_worker_sized_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || tx.send(work()))
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5))
        .expect("query analysis should finish within 5 seconds")
}

#[test]
fn deeply_nested_selections_are_refused_without_crashing() {
    let query = "{a".repeat(100_000) + &"}".repeat(100_000);
    assert!(
        on_worker_sized_stack(move || check_query_depth(&query, DEFAULT_MAX_QUERY_DEPTH)).is_err()
    );
}

#[test]
fn deeply_nested_argument_values_and_types_are_refused_without_crashing() {
    let list = format!("{{ a(b: {}{}) }}", "[".repeat(100_000), "]".repeat(100_000));
    let object = format!(
        "{{ a(b: {}1{}) }}",
        "{b:".repeat(100_000),
        "}".repeat(100_000)
    );
    let variable = format!(
        "query($v: {}Int{}) {{ a }}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    for query in [list, object, variable] {
        assert!(on_worker_sized_stack(move || analyze_query(&query).is_err()));
    }
}

#[test]
fn brackets_inside_strings_and_comments_do_not_count_as_nesting() {
    let open = "{[(".repeat(200);
    let query = format!(
        "# {open}\n{{ a(b: \"\\\" {open}\", c: \"\"\"{open} \" \\\"\"\" {open}\"\"\") {{ d }} }}"
    );
    assert_eq!(analyze_query(&query).unwrap().depth, 2);
}

#[test]
fn doubling_fragments_are_refused_quickly() {
    let mut query = String::from("{ ...F0 } ");
    for level in 0..60 {
        let next = level + 1;
        query += &format!("fragment F{level} on Query {{ ...F{next} ...F{next} }} ");
    }
    query += "fragment F60 on Query { apiVersion }";
    let result =
        on_worker_sized_stack(move || check_query_complexity(&query, DEFAULT_MAX_QUERY_COMPLEXITY));
    assert!(result.unwrap_err().contains("complexity"));
}

#[test]
fn a_long_chain_of_fragments_is_refused_without_crashing() {
    let mut query = String::from("{ ...F0 } ");
    for level in 0..20_000 {
        query += &format!("fragment F{level} on Query {{ ...F{} }} ", level + 1);
    }
    query += "fragment F20000 on Query { apiVersion }";
    assert!(on_worker_sized_stack(move || analyze_query(&query).is_err()));
}

/// These cost nothing by field count, so they reach validation; that must stay quick too.
#[test]
fn doubling_fragments_that_select_nothing_are_answered_quickly() {
    for last in ["...F0", "...Missing"] {
        let mut query = String::from("{ ...F0 } ");
        for level in 0..60 {
            let next = level + 1;
            query += &format!("fragment F{level} on Query {{ ...F{next} ...F{next} }} ");
        }
        query += &format!("fragment F60 on Query {{ {last} }}");
        let body = serde_json::json!({ "query": query }).to_string();
        on_worker_sized_stack(move || {
            let context = graphql::Context {
                jwks: graphql::JWKSet { keys: vec![] },
                redis_url: None,
                auth: Some(graphql::AuthSource::Session("0".into())),
                request_id: None,
                idempotency_key: None,
                client_action: None,
                guest_session_id: None,
                jwt_subject: None,
                admin_authorized: None,
                admin_resolution_source: None,
                account_status: None,
            };
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async {
                let response = graphql::graphql_handler::handle_graphql_request(
                    context,
                    body.into(),
                    std::sync::Arc::new(graphql::schema()),
                )
                .await
                .unwrap();
                drop(response);
            })
        });
    }
}

fn numbered(count: usize, write: impl Fn(usize) -> String) -> String {
    (0..count).map(write).collect()
}

/// R15: a fragment that nothing uses was not counted, but each wrong field in it was reported.
#[tokio::test]
async fn r15_unused_fragments_count_towards_the_limit() {
    let fields = numbered(500, |n| format!("x{n} "));
    let query = format!("{{ apiVersion }} fragment F on QueryRoot {{ {fields} }}");
    let refused = ask(guest(), &query).await.to_string();
    assert!(refused.contains("complexity"), "{refused:.300}");
}

#[tokio::test]
async fn r15_error_messages_stay_short() {
    let arguments = numbered(3000, |n| format!("x{n}: 1, "));
    let unknown_arguments = format!("{{ searchCategory({arguments}) {{ name }} }}");
    let unreadable = format!("{{ apiVersion }} \"{}\"", "x".repeat(30_000));
    for query in [unknown_arguments, unreadable] {
        let refused = ask(guest(), &query).await;
        assert!(
            refused["errors"][0]["message"].is_string(),
            "{refused:.300}"
        );
        let length = refused.to_string().len();
        assert!(length < 3000, "{length} bytes");
    }
}

#[tokio::test]
async fn r15_the_number_of_variables_is_limited() {
    let variables = numbered(2000, |n| format!("$x{n}: String "));
    let query = format!("query({variables}) {{ apiVersion }}");
    let refused = ask(guest(), &query).await.to_string();
    assert!(refused.contains("too many variables"), "{refused:.300}");
}

/// The longest thing the shop sends is a newsletter: up to 50,000 characters, which take up to
/// three bytes each in Bengali.
#[tokio::test]
async fn r15_large_requests_are_for_admins_only() {
    let query = format!("{{ apiVersion }} # {}", "x".repeat(150_000));
    let refused = ask(guest(), &query).await.to_string();
    assert!(refused.contains("too large"), "{refused:.300}");
    let answer = ask(admin(), &query).await;
    assert!(answer["errors"].is_null(), "{answer:.300}");
    let query = format!("{{ apiVersion }} # {}", "x".repeat(300_000));
    let refused = ask(admin(), &query).await.to_string();
    assert!(refused.contains("too large"), "{refused:.300}");
}
