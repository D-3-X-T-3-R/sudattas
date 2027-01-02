use crate::resolvers::grpc_client::connect_grpc_client_with_metadata;
use proto::proto::core::{SearchUserRequest, SearchUserRoleRequest};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tracing::warn;

pub const ADMIN_ROLE_NAME: &str = "admin";
pub const SUPER_ADMIN_ROLE_NAME: &str = "super_admin";

/// The status of an account that could not be looked up just now. Such an account may look around,
/// but not change anything.
pub const ACCOUNT_STATUS_UNKNOWN: &str = "unknown";

#[derive(Clone)]
pub struct AdminResolution {
    /// Numeric UserID behind the Google `sub`, or `None` if nobody has registered it yet.
    pub user_id: Option<i64>,
    pub is_admin: bool,
    pub source: &'static str,
    /// Resolved `UserStatuses.code` ("active" | "inactive" | "suspended"), or `None` if the
    /// user has never had a status set. `None` also when this resolution short-circuited
    /// before a user row was found/loaded (e.g. no such user) — never treated as deactivated
    /// in that case, only an explicit "inactive"/"suspended" code counts.
    pub account_status: Option<String>,
}

#[derive(Clone)]
struct CacheEntry {
    user_id: i64,
    is_admin: bool,
    account_status: Option<String>,
    expires_at: Instant,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, CacheEntry>,
    /// Raised whenever an admin changes an account or a role. A lookup that started before the
    /// change may have read the old values, so its answer is not kept.
    version: u64,
}

static ADMIN_ROLE_CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);

/// Most sign-ins that are remembered at once.
const MAX_CACHE_ENTRIES: usize = 10_000;

/// A panic elsewhere cannot leave the cache half changed, so it is used even then.
fn cache() -> MutexGuard<'static, Cache> {
    ADMIN_ROLE_CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Makes a change to an account or a role apply to the next request.
pub fn forget_all() {
    let mut cache = cache();
    cache.entries.clear();
    cache.version += 1;
}

fn cache_ttl() -> Duration {
    let secs = std::env::var("ADMIN_ROLE_CACHE_TTL_SEC")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(300);
    Duration::from_secs(secs.max(1))
}

fn is_admin_role_name(role_name: &str) -> bool {
    matches!(
        role_name.trim().to_lowercase().as_str(),
        ADMIN_ROLE_NAME | SUPER_ADMIN_ROLE_NAME
    )
}

/// The remembered answer, or the cache version that a new answer must be stored with.
fn cache_get(jwt_sub: &str) -> Result<CacheEntry, u64> {
    let cache = cache();
    match cache.entries.get(jwt_sub) {
        Some(entry) if entry.expires_at > Instant::now() => Ok(entry.clone()),
        _ => Err(cache.version),
    }
}

fn cache_put(
    version: u64,
    jwt_sub: &str,
    user_id: i64,
    is_admin: bool,
    account_status: Option<String>,
) {
    let mut cache = cache();
    if cache.version != version {
        return;
    }
    let now = Instant::now();
    if cache.entries.len() >= MAX_CACHE_ENTRIES {
        cache.entries.retain(|_, entry| entry.expires_at > now);
        if cache.entries.len() >= MAX_CACHE_ENTRIES {
            cache.entries.clear();
        }
    }
    cache.entries.insert(
        jwt_sub.to_string(),
        CacheEntry {
            user_id,
            is_admin,
            account_status,
            expires_at: now + cache_ttl(),
        },
    );
}

pub async fn resolve_admin_from_db(
    jwt_sub: &str,
    request_id: Option<&str>,
) -> Result<AdminResolution, String> {
    let version = match cache_get(jwt_sub) {
        Ok(entry) => {
            return Ok(AdminResolution {
                user_id: Some(entry.user_id),
                is_admin: entry.is_admin,
                source: "cache",
                account_status: entry.account_status,
            })
        }
        Err(version) => version,
    };

    let mut client = connect_grpc_client_with_metadata(request_id)
        .await
        .map_err(|e| e.message)?;

    let user_resp = client
        .search_user(SearchUserRequest {
            user_id: None,
            username: None,
            email: None,
            auth_provider: Some("google".to_string()),
            google_sub: Some(jwt_sub.to_string()),
            full_name: None,
            address: None,
            phone: None,
            role_id: None,
            user_status_id: None,
            limit: Some(1),
            offset: Some(0),
        })
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();

    let Some(user) = user_resp.items.into_iter().next() else {
        // Not cached: a customer who registers a moment later must be recognised at once.
        return Ok(AdminResolution {
            user_id: None,
            is_admin: false,
            source: "db",
            account_status: None,
        });
    };

    // Carry the resolved status through every path below — a customer with no role_id can
    // still be deactivated, so "not admin" must never imply "not deactivated."
    let account_status = user.user_status.clone();

    let Some(role_id) = user.role_id else {
        cache_put(
            version,
            jwt_sub,
            user.user_id,
            false,
            account_status.clone(),
        );
        return Ok(AdminResolution {
            user_id: Some(user.user_id),
            is_admin: false,
            source: "db",
            account_status,
        });
    };

    let role_resp = client
        .search_user_role(SearchUserRoleRequest { role_id })
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();

    let role_name = role_resp
        .items
        .into_iter()
        .next()
        .map(|r| r.role_name)
        .unwrap_or_default();
    let is_admin = is_admin_role_name(&role_name);
    cache_put(
        version,
        jwt_sub,
        user.user_id,
        is_admin,
        account_status.clone(),
    );
    Ok(AdminResolution {
        user_id: Some(user.user_id),
        is_admin,
        source: "db",
        account_status,
    })
}

/// Resolve account_status by internal numeric user_id — used for the trusted internal-customer
/// auth path (`X-Internal-Auth` + `X-Customer-User-Id`, e.g. the invoice-download proxy), which
/// already knows the exact user_id and has no JWT `sub`/google_sub to key the admin-role cache
/// on. Deliberately uncached: this path's request volume is far lower than every JWT request,
/// so correctness (no stale window) matters more than shaving a DB round trip here.
pub async fn resolve_account_status_by_user_id(
    user_id: i64,
    request_id: Option<&str>,
) -> Option<String> {
    match look_up_account_status(user_id, request_id).await {
        Ok(status) => status,
        Err(err) => {
            warn!(error = %err, "Internal-customer account status lookup failed");
            Some(ACCOUNT_STATUS_UNKNOWN.to_string())
        }
    }
}

async fn look_up_account_status(
    user_id: i64,
    request_id: Option<&str>,
) -> Result<Option<String>, String> {
    let mut client = connect_grpc_client_with_metadata(request_id)
        .await
        .map_err(|e| e.message)?;

    let user_resp = client
        .search_user(SearchUserRequest {
            user_id: Some(user_id),
            username: None,
            email: None,
            auth_provider: None,
            google_sub: None,
            full_name: None,
            address: None,
            phone: None,
            role_id: None,
            user_status_id: None,
            limit: Some(1),
            offset: Some(0),
        })
        .await
        .map_err(|e| e.message().to_string())?
        .into_inner();

    Ok(user_resp
        .items
        .into_iter()
        .next()
        .and_then(|u| u.user_status))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m8_the_number_of_remembered_sign_ins_is_limited() {
        let version = cache().version;
        for n in 0..=MAX_CACHE_ENTRIES {
            cache_put(version, &format!("login-{n}"), 1, false, None);
        }
        let remembered = cache().entries.len();
        assert!(
            (1..=MAX_CACHE_ENTRIES).contains(&remembered),
            "{remembered}"
        );
        assert!(cache_get(&format!("login-{MAX_CACHE_ENTRIES}")).is_ok());
    }
}
