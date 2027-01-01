//! H28: integration tests must never open the shop's own database.

mod integration_common;

use integration_common::{test_db_url, test_db_url_optional};

const LIVE: &str = "mysql://someone:x@127.0.0.1:3306/SUDATTAS";
const CLONE: &str = "mysql://someone:x@127.0.0.1:3306/SUDATTAS_CLONED";

fn set(name: &str, value: Option<&str>) {
    match value {
        Some(value) => std::env::set_var(name, value),
        None => std::env::remove_var(name),
    }
}

/// One test, because the cases share the process environment.
#[test]
fn only_a_clearly_named_test_database_is_accepted() {
    // Loads .env now, so that it cannot refill the variables cleared below.
    core_operations::load_env_once();
    set("CI", None);
    set("GITHUB_ACTIONS", None);

    set("DATABASE_URL", Some(LIVE));
    set("TEST_DATABASE_URL", None);
    assert_eq!(test_db_url_optional(), None, "fell back to DATABASE_URL");

    // H29: opening the test database also turns off real emails and push messages.
    set("EMAIL_PROVIDER", Some("resend"));
    set("NTFY_TOPIC", Some("shop"));
    set("TEST_DATABASE_URL", Some(CLONE));
    // A large value can hang on an encrypted connection.
    assert_eq!(test_db_url(), format!("{CLONE}?ssl-mode=DISABLED"));
    assert_eq!(std::env::var("EMAIL_PROVIDER").as_deref(), Ok("log"));
    assert_eq!(std::env::var("NTFY_TOPIC").as_deref(), Ok(""));

    set("TEST_DATABASE_URL", Some(LIVE));
    assert!(
        std::panic::catch_unwind(test_db_url).is_err(),
        "accepted the shop's database"
    );

    // GitHub's throwaway MySQL uses the shop's schema name.
    set("CI", Some("true"));
    set("GITHUB_ACTIONS", Some("true"));
    assert_eq!(test_db_url(), format!("{LIVE}?ssl-mode=DISABLED"));
}
