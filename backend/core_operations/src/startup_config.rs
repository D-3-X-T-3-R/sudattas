use std::net::SocketAddr;

const STRICT_REQUIRED_ENV_KEYS: &[&str] = &[
    "DATABASE_URL",
    "REDIS_URL",
    "RAZORPAY_KEY_ID",
    "RAZORPAY_KEY_SECRET",
    "SHIPROCKET_EMAIL",
    "SHIPROCKET_PASSWORD",
    "R2_ACCOUNT_ID",
    "R2_ACCESS_KEY_ID",
    "R2_SECRET_ACCESS_KEY",
    "R2_ENDPOINT",
    "R2_BUCKET_NAME",
    "R2_PUBLIC_URL",
    "STOREFRONT_URL",
    "RAZORPAY_WEBHOOK_SECRET",
    "SHIPROCKET_WEBHOOK_SECRET",
];

#[derive(Debug, Clone)]
pub struct StartupConfig {
    pub grpc_server_addr: SocketAddr,
    pub grpc_metrics_addr: SocketAddr,
}

impl StartupConfig {
    pub fn from_env() -> Result<Self, String> {
        Self::read().map_err(proto::environment::explain)
    }

    fn read() -> Result<Self, String> {
        let grpc_server_addr = parse_socket_addr_or_default("GRPC_SERVER", "127.0.0.1:50051")?;
        let grpc_metrics_addr =
            parse_socket_addr_or_default("GRPC_METRICS_ADDR", "127.0.0.1:9090")?;
        let production_env = proto::environment::production()?;
        let strict_startup_validation =
            parse_bool_or_default("STRICT_STARTUP_VALIDATION", production_env)?;
        refuse_unencrypted_remote_database()?;
        let grpc_auth_required = production_env || strict_startup_validation;

        if strict_startup_validation {
            for key in STRICT_REQUIRED_ENV_KEYS {
                require_non_empty_env(key)?;
            }
            require_real_email_provider()?;
            if std::env::var_os("OUTBOX_DELIVER_FAIL").is_some() {
                return Err("OUTBOX_DELIVER_FAIL stops every email; it is for tests only".into());
            }
        }
        if grpc_auth_required {
            require_grpc_auth_token()?;
        } else if !grpc_server_addr.ip().is_loopback() && require_grpc_auth_token().is_err() {
            return Err(format!(
                "GRPC_AUTH_TOKEN is required because GRPC_SERVER ({grpc_server_addr}) can be reached \
                 from other machines"
            ));
        }

        Ok(Self {
            grpc_server_addr,
            grpc_metrics_addr,
        })
    }
}

/// Turning off encryption to MySQL is only safe on the same machine.
fn refuse_unencrypted_remote_database() -> Result<(), String> {
    let Some(url) = std::env::var("DATABASE_URL")
        .ok()
        .and_then(|raw| reqwest::Url::parse(raw.trim()).ok())
    else {
        return Ok(()); // Connecting reports a missing or malformed address.
    };
    let unencrypted = url.query_pairs().any(|(key, value)| {
        matches!(&*key, "ssl-mode" | "sslmode") && value.eq_ignore_ascii_case("disabled")
    });
    let host = url.host_str().unwrap_or_default();
    let host = host.trim_matches(['[', ']']);
    let on_this_machine = match host.parse::<std::net::IpAddr>() {
        Ok(ip) => ip.is_loopback(),
        // A name without a dot is localhost or another container.
        Err(_) => !host.contains('.'),
    };
    if unencrypted && !on_this_machine {
        return Err(format!(
            "DATABASE_URL turns off encryption (ssl-mode=DISABLED) for a database on another \
             machine ({host}); use ssl-mode=REQUIRED"
        ));
    }
    Ok(())
}

fn require_non_empty_env(key: &str) -> Result<(), String> {
    match std::env::var(key) {
        Ok(raw) if !raw.trim().is_empty() => Ok(()),
        _ => Err(format!(
            "{key} is required when strict startup validation is enabled"
        )),
    }
}

/// `EMAIL_PROVIDER` defaults to a log-only no-op provider (see `notifications::email_provider`)
/// so that leaving it unset in production silently drops every transactional email
/// (order confirmation, shipped, delivered, refund) while writing full customer PII
/// (name, address, order details) into application logs. Require it to be explicitly
/// set to a real provider whenever strict startup validation is on.
fn require_real_email_provider() -> Result<(), String> {
    match std::env::var("EMAIL_PROVIDER") {
        Ok(raw) if raw.trim().eq_ignore_ascii_case("resend") => {
            require_non_empty_env("RESEND_API_KEY")?;
            require_non_empty_env("EMAIL_FROM")?;
            Ok(())
        }
        _ => Err(
            "EMAIL_PROVIDER must be set to 'resend' (with RESEND_API_KEY and EMAIL_FROM) \
             when strict startup validation is enabled; the default log-only provider never \
             sends customer email and logs PII"
                .to_string(),
        ),
    }
}

fn require_grpc_auth_token() -> Result<(), String> {
    match std::env::var("GRPC_AUTH_TOKEN") {
        Ok(raw) if !raw.trim().is_empty() => Ok(()),
        _ => Err(
            "GRPC_AUTH_TOKEN is required in production or when STRICT_STARTUP_VALIDATION=true"
                .to_string(),
        ),
    }
}

fn parse_socket_addr_or_default(key: &str, default: &str) -> Result<SocketAddr, String> {
    let raw = std::env::var(key).unwrap_or_else(|_| default.to_string());
    raw.parse::<SocketAddr>()
        .map_err(|_| format!("{key} must be a valid socket address, got '{raw}'"))
}

fn parse_bool_or_default(key: &str, default: bool) -> Result<bool, String> {
    match std::env::var(key) {
        Ok(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!(
                "{key} must be one of 1/0,true/false,yes/no,on/off, got '{raw}'"
            )),
        },
        Err(_) => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, MutexGuard, OnceLock};

    fn startup_env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn tracked_env_keys() -> Vec<&'static str> {
        let mut keys = vec![
            "APP_ENV",
            "RUST_ENV",
            "NODE_ENV",
            "STRICT_STARTUP_VALIDATION",
            "GRPC_SERVER",
            "GRPC_METRICS_ADDR",
            "EMAIL_PROVIDER",
            "RESEND_API_KEY",
            "EMAIL_FROM",
            "CANCEL_WINDOW_HOURS",
            "RETURN_WINDOW_DAYS",
            "PICKUP_DELAY_HOURS",
            "FREE_SHIPPING_THRESHOLD_MINOR",
            "SHIPROCKET_PICKUP_LOCATION",
            "OUTBOX_DELIVER_FAIL",
            "GRPC_AUTH_TOKEN",
        ];
        keys.extend(STRICT_REQUIRED_ENV_KEYS.iter().copied());
        keys
    }

    struct StartupEnvGuard {
        _lock: MutexGuard<'static, ()>,
        originals: Vec<(&'static str, Option<String>)>,
    }

    impl StartupEnvGuard {
        fn new() -> Self {
            let lock = startup_env_lock()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let originals = tracked_env_keys()
                .into_iter()
                .map(|key| (key, std::env::var(key).ok()))
                .collect();
            Self {
                _lock: lock,
                originals,
            }
        }

        fn set(&self, key: &str, value: &str) {
            std::env::set_var(key, value);
        }

        fn remove(&self, key: &str) {
            std::env::remove_var(key);
        }
    }

    impl Drop for StartupEnvGuard {
        fn drop(&mut self) {
            for (key, previous) in &self.originals {
                match previous {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }

    fn set_all_strict_required_envs(env: &StartupEnvGuard) {
        for key in STRICT_REQUIRED_ENV_KEYS {
            env.set(key, &format!("{key}_value"));
        }
        env.set("EMAIL_PROVIDER", "resend");
        env.set("RESEND_API_KEY", "test_resend_key");
        env.set("EMAIL_FROM", "orders@example.com");
    }

    #[test]
    fn an_unencrypted_database_connection_must_stay_on_this_machine() {
        let env = StartupEnvGuard::new();
        for key in ["RUST_ENV", "NODE_ENV", "STRICT_STARTUP_VALIDATION"] {
            env.remove(key);
        }
        env.set("APP_ENV", "development");
        for (url, allowed) in [
            ("mysql://u:p@mysql:3306/SHOP?ssl-mode=DISABLED", true),
            ("mysql://u:p@127.0.0.1:3306/SHOP?ssl-mode=DISABLED", true),
            ("mysql://u:p@localhost/SHOP?sslmode=disabled", true),
            ("mysql://u:p@[::1]:3306/SHOP?ssl-mode=DISABLED", true),
            (
                "mysql://u:p@db.example.com:3306/SHOP?ssl-mode=DISABLED",
                false,
            ),
            (
                "mysql://u:p@10.0.0.5:3306/SHOP?charset=utf8mb4&sslmode=disabled",
                false,
            ),
            (
                "mysql://u:p@[2001:db8::1]:3306/SHOP?ssl-mode=DISABLED",
                false,
            ),
            ("mysql://u:p@db.example.com:3306/SHOP", true),
            (
                "mysql://u:p@db.example.com:3306/SHOP?ssl-mode=REQUIRED",
                true,
            ),
        ] {
            env.set("DATABASE_URL", url);
            match StartupConfig::from_env() {
                Ok(_) => assert!(allowed, "accepted {url}"),
                Err(error) => {
                    assert!(!allowed, "refused {url}: {error}");
                    assert!(error.contains("ssl-mode"), "{error}");
                    assert!(!error.contains("u:p"), "shows the password: {error}");
                }
            }
        }
    }

    #[test]
    fn m10_every_check_runs_unless_app_env_says_development() {
        let env = StartupEnvGuard::new();
        for key in tracked_env_keys() {
            env.remove(key);
        }
        let error = StartupConfig::from_env().expect_err("started without any settings");
        assert!(error.contains("DATABASE_URL is required"), "{error}");
        assert!(error.contains("set APP_ENV=development"), "{error}");

        env.set("APP_ENV", "prod");
        let error = StartupConfig::from_env().expect_err("accepted an unknown name");
        assert!(error.contains("APP_ENV must be"), "{error}");

        env.set("APP_ENV", "development");
        let config = StartupConfig::from_env().expect("a development PC needs no settings");
        assert!(config.grpc_server_addr.ip().is_loopback());
        assert!(config.grpc_metrics_addr.ip().is_loopback());
    }

    /// Without a token, anyone who reaches the port can do everything an admin can.
    #[test]
    fn l3_without_a_token_only_this_machine_can_connect() {
        let env = StartupEnvGuard::new();
        for key in tracked_env_keys() {
            env.remove(key);
        }
        env.set("APP_ENV", "development");
        for (address, needs_token) in [
            ("127.0.0.1:50051", false),
            ("[::1]:50051", false),
            ("0.0.0.0:50051", true),
            ("192.168.1.20:50051", true),
        ] {
            env.set("GRPC_SERVER", address);
            env.set("GRPC_AUTH_TOKEN", " ");
            match StartupConfig::from_env() {
                Ok(_) => assert!(!needs_token, "{address} is open to the network"),
                Err(error) => {
                    assert!(needs_token, "{address}: {error}");
                    assert!(error.contains("GRPC_AUTH_TOKEN"), "{error}");
                }
            }
            env.set("GRPC_AUTH_TOKEN", "token");
            StartupConfig::from_env().expect(address);
        }
    }

    #[test]
    fn m11_production_names_the_setting_that_is_missing() {
        let env = StartupEnvGuard::new();
        let settings = [
            "STOREFRONT_URL",
            "RAZORPAY_WEBHOOK_SECRET",
            "SHIPROCKET_WEBHOOK_SECRET",
        ];
        for missing in settings {
            set_all_strict_required_envs(&env);
            env.set("APP_ENV", "production");
            env.set("GRPC_AUTH_TOKEN", "token");
            for key in settings {
                env.set(key, "set");
            }
            StartupConfig::from_env().expect("everything is set");
            env.remove(missing);
            let error = StartupConfig::from_env().expect_err(missing);
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn m11_production_refuses_the_test_switch_that_stops_emails() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("GRPC_AUTH_TOKEN", "token");
        env.set("OUTBOX_DELIVER_FAIL", "1");
        env.set("APP_ENV", "production");
        let error = StartupConfig::from_env().expect_err("started without emails");
        assert!(error.contains("OUTBOX_DELIVER_FAIL"), "{error}");
        env.set("APP_ENV", "test");
        StartupConfig::from_env().expect("the tests use it");
    }

    #[test]
    fn production_mode_requires_grpc_auth_token() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.remove("GRPC_AUTH_TOKEN");
        env.set("APP_ENV", "production");
        env.remove("RUST_ENV");
        env.remove("NODE_ENV");
        env.remove("STRICT_STARTUP_VALIDATION");

        let err = StartupConfig::from_env()
            .expect_err("startup should fail in production when GRPC_AUTH_TOKEN is missing");
        assert!(
            err.contains(
                "GRPC_AUTH_TOKEN is required in production or when STRICT_STARTUP_VALIDATION=true"
            ),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn production_mode_still_requires_grpc_auth_token_when_strict_override_is_false() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.remove("GRPC_AUTH_TOKEN");
        env.set("APP_ENV", "production");
        env.set("STRICT_STARTUP_VALIDATION", "false");

        let err = StartupConfig::from_env().expect_err(
            "startup should fail in production when GRPC_AUTH_TOKEN is missing, even with strict override disabled",
        );
        assert!(
            err.contains(
                "GRPC_AUTH_TOKEN is required in production or when STRICT_STARTUP_VALIDATION=true"
            ),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn strict_validation_rejects_empty_grpc_auth_token() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("STRICT_STARTUP_VALIDATION", "true");
        env.set("APP_ENV", "development");
        env.set("GRPC_AUTH_TOKEN", "   ");

        let err = StartupConfig::from_env()
            .expect_err("startup should fail when GRPC_AUTH_TOKEN is empty/whitespace");
        assert!(
            err.contains(
                "GRPC_AUTH_TOKEN is required in production or when STRICT_STARTUP_VALIDATION=true"
            ),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn production_mode_allows_startup_when_grpc_auth_token_is_set() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("APP_ENV", "production");
        env.remove("RUST_ENV");
        env.remove("NODE_ENV");
        env.remove("STRICT_STARTUP_VALIDATION");
        env.set("GRPC_AUTH_TOKEN", "expected_token");

        let config = StartupConfig::from_env()
            .expect("startup should pass in production when GRPC_AUTH_TOKEN is configured");
        assert_eq!(
            config.grpc_server_addr,
            "127.0.0.1:50051".parse().expect("valid grpc addr")
        );
        assert_eq!(
            config.grpc_metrics_addr,
            "127.0.0.1:9090".parse().expect("valid metrics addr")
        );
    }

    #[test]
    fn strict_validation_rejects_missing_email_provider() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("APP_ENV", "development");
        env.set("STRICT_STARTUP_VALIDATION", "true");
        env.set("GRPC_AUTH_TOKEN", "expected_token");
        env.remove("EMAIL_PROVIDER");

        let err = StartupConfig::from_env().expect_err(
            "startup should fail under strict validation when EMAIL_PROVIDER is not set to a real provider",
        );
        assert!(
            err.contains("EMAIL_PROVIDER must be set to 'resend'"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn strict_validation_rejects_resend_provider_without_api_key() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("APP_ENV", "development");
        env.set("STRICT_STARTUP_VALIDATION", "true");
        env.set("GRPC_AUTH_TOKEN", "expected_token");
        env.remove("RESEND_API_KEY");

        let err = StartupConfig::from_env().expect_err(
            "startup should fail when EMAIL_PROVIDER=resend but RESEND_API_KEY is missing",
        );
        assert!(
            err.contains("RESEND_API_KEY is required"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn strict_validation_accepts_resend_email_provider() {
        let env = StartupEnvGuard::new();
        set_all_strict_required_envs(&env);
        env.set("APP_ENV", "development");
        env.set("STRICT_STARTUP_VALIDATION", "true");
        env.set("GRPC_AUTH_TOKEN", "expected_token");
        for key in [
            "CANCEL_WINDOW_HOURS",
            "RETURN_WINDOW_DAYS",
            "PICKUP_DELAY_HOURS",
            "FREE_SHIPPING_THRESHOLD_MINOR",
            "SHIPROCKET_PICKUP_LOCATION",
        ] {
            env.remove(key);
        }

        StartupConfig::from_env().expect(
            "startup should pass under strict validation with EMAIL_PROVIDER=resend configured",
        );
    }

    #[test]
    fn non_production_without_strict_validation_allows_missing_grpc_auth_token() {
        let env = StartupEnvGuard::new();
        env.set("APP_ENV", "development");
        env.set("STRICT_STARTUP_VALIDATION", "false");
        env.remove("GRPC_AUTH_TOKEN");

        let config = StartupConfig::from_env().expect(
            "non-production startup should allow missing GRPC_AUTH_TOKEN when strict validation is disabled",
        );
        assert_eq!(
            config.grpc_server_addr,
            "127.0.0.1:50051".parse().expect("valid grpc addr")
        );
    }
}
