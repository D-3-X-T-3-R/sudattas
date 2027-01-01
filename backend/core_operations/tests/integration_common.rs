/// H29: .env may select the real email provider and push server. Call before using a database.
#[allow(dead_code)]
pub fn disable_real_messages() {
    core_operations::load_env_once();
    std::env::set_var("EMAIL_PROVIDER", "log");
    std::env::set_var("NTFY_TOPIC", "");
}

/// The test database from `TEST_DATABASE_URL`, without encryption: sqlx 0.8 can hang while sending
/// a large value, such as an invoice, over an encrypted connection (sqlx issue 4248). Never falls back to `DATABASE_URL`: that is the
/// shop's own database, and these tests change and delete rows.
#[allow(dead_code)]
pub fn test_db_url() -> String {
    test_db_url_optional().expect("TEST_DATABASE_URL must be set for integration tests")
}

/// Same as `test_db_url()` but returns `None` when it is not set (allows tests to skip).
/// Panics when it does not name a test database.
#[allow(dead_code)]
pub fn test_db_url_optional() -> Option<String> {
    disable_real_messages();
    let url = std::env::var("TEST_DATABASE_URL")
        .ok()
        .filter(|url| !url.trim().is_empty())?;
    let without_query = url.split('?').next().unwrap_or("");
    let schema = without_query.rsplit('/').next().unwrap_or("");
    let upper = schema.to_ascii_uppercase();
    // GitHub's MySQL lives only as long as the job, and its schema is called SUDATTAS.
    let throwaway_ci = ["CI", "GITHUB_ACTIONS"]
        .iter()
        .all(|name| std::env::var(name).as_deref() == Ok("true"))
        && without_query.contains("@127.0.0.1:3306/");
    assert!(
        upper.contains("TEST") || upper.contains("CLONED") || throwaway_ci,
        "TEST_DATABASE_URL points at `{schema}`, which is not a test database: \
         its name must contain TEST or CLONED"
    );
    Some(format!("{without_query}?ssl-mode=DISABLED"))
}
