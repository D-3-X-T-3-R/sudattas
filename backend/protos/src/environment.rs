//! Whether this is the live shop. Both programs ask here, so they cannot disagree. It sits in this
//! crate because it is the only one they share.

const KEYS: [&str; 3] = ["APP_ENV", "RUST_ENV", "NODE_ENV"];
const DEVELOPMENT: [&str; 4] = ["development", "dev", "local", "test"];

/// `false` only when `APP_ENV` (or `RUST_ENV`, `NODE_ENV`) names a development setup. When nothing
/// is set the answer is `true`, so a server that was never told still runs every safety check.
pub fn production() -> Result<bool, String> {
    decide(|key| std::env::var(key).ok())
}

/// For code that runs after startup, where a name that is not known cannot be reported any more.
pub fn is_production() -> bool {
    production().unwrap_or(true)
}

/// Adds the likely reason to a startup error on a development PC.
pub fn explain(error: String) -> String {
    if KEYS.iter().any(|key| std::env::var_os(key).is_some()) {
        return error;
    }
    format!(
        "{error}. APP_ENV is not set, so the settings are checked as on the live server. On a \
         development PC, set APP_ENV=development in backend/.env"
    )
}

fn decide(setting: impl Fn(&str) -> Option<String>) -> Result<bool, String> {
    let (mut production, mut development) = (false, false);
    for key in KEYS {
        let value = setting(key).unwrap_or_default().trim().to_ascii_lowercase();
        match value.as_str() {
            "" => {}
            "production" => production = true,
            name if DEVELOPMENT.contains(&name) => development = true,
            other => {
                return Err(format!(
                    "{key} must be production or development, got '{other}'"
                ))
            }
        }
    }
    Ok(production || !development)
}

#[cfg(test)]
mod tests {
    use super::decide;

    fn with(values: &[(&str, &str)]) -> Result<bool, String> {
        decide(|key| {
            let found = values.iter().find(|(name, _)| *name == key);
            found.map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn only_a_development_name_relaxes_the_checks() {
        for name in ["development", "dev", "local", "test", " Development "] {
            assert_eq!(with(&[("APP_ENV", name)]), Ok(false), "{name}");
        }
        for name in ["production", "Production", "", "  "] {
            assert_eq!(with(&[("APP_ENV", name)]), Ok(true), "{name}");
        }
        assert_eq!(with(&[]), Ok(true));
        let both = [("APP_ENV", "development"), ("NODE_ENV", "production")];
        assert_eq!(with(&both), Ok(true));
    }

    #[test]
    fn a_name_that_is_not_known_is_refused() {
        for name in ["prod", "staging", "prodution"] {
            let error = with(&[("APP_ENV", name)]).unwrap_err();
            assert!(error.contains("APP_ENV") && error.contains(name), "{error}");
        }
    }
}
