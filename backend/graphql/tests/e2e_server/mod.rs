/// The server the E2E tests talk to. They change and delete orders, and nothing in a URL shows
/// which database is behind it, so the caller must say that it is a test server.
pub fn base_url() -> String {
    let is_set = |name: &str, value: &str| std::env::var(name).as_deref() == Ok(value);
    assert!(
        is_set("E2E_TEST_SERVER", "1")
            || (is_set("CI", "true") && is_set("GITHUB_ACTIONS", "true")),
        "E2E tests need a server on a test database: use run_e2e_local, or set E2E_TEST_SERVER=1"
    );
    std::env::var("GRAPHQL_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string())
        .trim_end_matches('/')
        .to_string()
}
