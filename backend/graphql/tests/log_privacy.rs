//! H5: `#[instrument]` without `skip_all` writes every argument to the log.

use graphql::security::jwt_validator::validate_token;
use graphql::{schema, AuthSource, Context, JWKSet};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::format::FmtSpan;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn tokens_and_passwords_are_not_logged() {
    let log = Log::default();
    let writer = log.clone();
    // Same span events as the server, at the most detailed level of this crate.
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter("graphql=trace")
        .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
        .json()
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    std::env::set_var("OAUTH_DOMAIN", "https://accounts.google.com");
    std::env::set_var("OAUTH_AUDIENCE", "test-audience");
    std::env::set_var("GRPC_URL", "http://127.0.0.1:1");
    std::env::set_var("GRPC_CONNECT_RETRIES", "0");
    let _ = validate_token("Bearer secret-token", &JWKSet { keys: vec![] });

    let context = Context {
        jwks: JWKSet { keys: vec![] },
        redis_url: None,
        auth: Some(AuthSource::InternalService),
        request_id: None,
        idempotency_key: None,
        client_action: None,
        guest_session_id: None,
        jwt_subject: None,
        admin_authorized: None,
        admin_resolution_source: None,
        account_status: None,
    };
    let query = r#"mutation { createUser(input: {
        username: "x", email: "secret-email@example.invalid", authProvider: "email",
        passwordPlain: "secret-password", phone: "secret-phone"
    }) { userId } }"#;
    juniper::execute(query, None, &schema(), &juniper::Variables::new(), &context)
        .await
        .expect("valid query");

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        log.contains("validate_token") && log.contains("create_user"),
        "{log}"
    );
    for secret in [
        "secret-token",
        "secret-password",
        "secret-email",
        "secret-phone",
    ] {
        assert!(!log.contains(secret), "{secret} was logged");
    }
}

fn check(dir: &std::path::Path, unsafe_lines: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check(&path, unsafe_lines);
        } else {
            for (number, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                if line.trim_start().starts_with("#[instrument") && !line.contains("skip_all") {
                    unsafe_lines.push(format!("{}:{}", path.display(), number + 1));
                }
            }
        }
    }
}

#[test]
fn every_logged_function_leaves_its_arguments_out() {
    let mut unsafe_lines = Vec::new();
    check(
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
        &mut unsafe_lines,
    );
    assert!(unsafe_lines.is_empty(), "{unsafe_lines:#?}");
}
