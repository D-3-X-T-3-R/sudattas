//! Per-visitor request limits for the public routes.

use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroU32;
use std::sync::Arc;
use warp::{Filter, Rejection};

#[derive(Debug)]
pub struct RateLimited {}
impl warp::reject::Reject for RateLimited {}

/// `None` means the limit is switched off.
pub type Limiter = Option<Arc<DefaultKeyedRateLimiter<String>>>;

/// A limiter for this many requests a minute from each visitor. `0` switches it off.
pub fn per_minute(requests: u32) -> Limiter {
    NonZeroU32::new(requests).map(|n| Arc::new(RateLimiter::keyed(Quota::per_minute(n))))
}

fn parse_first_forwarded_ip(raw: &str) -> Option<IpAddr> {
    raw.split(',')
        .find_map(|part| part.trim().parse::<IpAddr>().ok())
}

fn resolve_client_ip(
    remote: Option<SocketAddr>,
    x_forwarded_for: Option<&str>,
    x_real_ip: Option<&str>,
    trust_proxy_headers: bool,
) -> Option<IpAddr> {
    if trust_proxy_headers {
        let forwarded = x_real_ip
            .and_then(|raw| raw.trim().parse::<IpAddr>().ok())
            .or_else(|| x_forwarded_for.and_then(parse_first_forwarded_ip));
        if forwarded.is_some() {
            return forwarded;
        }
    }
    remote.map(|addr| addr.ip())
}

fn hash_key(input: &str) -> String {
    let mut hasher = DefaultHasher::new();
    input.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn resolve_key(
    ip: Option<IpAddr>,
    session_id: Option<&str>,
    authorization: Option<&str>,
) -> Option<String> {
    let hashed = |kind: &str, value: Option<&str>| {
        let value = value.map(str::trim).filter(|v| !v.is_empty())?;
        Some(format!("{kind}:{}", hash_key(value)))
    };
    ip.map(|ip| format!("ip:{ip}"))
        .or_else(|| hashed("sid", session_id))
        .or_else(|| hashed("auth", authorization))
}

/// Takes one request from the visitor's allowance. Put it after the path and method of a route:
/// warp tries each route in turn, so a limit in front of them also counts other routes' requests.
pub fn limit_requests(
    limiter: Limiter,
    trust_proxy_headers: bool,
) -> impl Filter<Extract = (), Error = Rejection> + Clone {
    warp::addr::remote()
        .and(warp::header::optional::<String>("x-forwarded-for"))
        .and(warp::header::optional::<String>("x-real-ip"))
        .and(warp::header::optional::<String>("x-session-id"))
        .and(warp::header::optional::<String>("authorization"))
        .and(warp::any().map(move || limiter.clone()))
        .and_then(
            move |addr: Option<SocketAddr>,
                  x_forwarded_for: Option<String>,
                  x_real_ip: Option<String>,
                  session_id: Option<String>,
                  authorization: Option<String>,
                  limiter: Limiter| async move {
                let Some(limiter) = limiter else {
                    return Ok(());
                };
                let ip = resolve_client_ip(
                    addr,
                    x_forwarded_for.as_deref(),
                    x_real_ip.as_deref(),
                    trust_proxy_headers,
                );
                match resolve_key(ip, session_id.as_deref(), authorization.as_deref()) {
                    Some(key) if limiter.check_key(&key).is_ok() => Ok(()),
                    _ => Err(warp::reject::custom(RateLimited {})),
                }
            },
        )
        .untuple_one()
}
