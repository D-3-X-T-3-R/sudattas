//! M11, M12: signing in while Google cannot be reached, or after it has changed its keys. A local
//! server stands in for Google.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use graphql::security::jwks_loader::{JWKSet, LoginKeys};
use graphql::security::jwt_validator::validate_token;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use warp::Filter;

const LONG: Duration = Duration::from_secs(3600);

/// The address of the stand-in is a process-wide setting, so the tests take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Default)]
struct Google {
    key_ids: Arc<Mutex<Vec<&'static str>>>,
    asked: Arc<AtomicUsize>,
    down: Arc<AtomicBool>,
}

impl Google {
    async fn start(key_ids: &[&'static str]) -> (Self, tokio::sync::MutexGuard<'static, ()>) {
        let turn = TURN.lock().await;
        let google = Self::default();
        *google.key_ids.lock().unwrap() = key_ids.to_vec();
        let (listener, state) = (
            tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(),
            google.clone(),
        );
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::env::set_var("OAUTH_DOMAIN", &address);
        let configuration = warp::path!(".well-known" / "openid-configuration").map(move || {
            warp::reply::json(&json!({
                "issuer": address, "jwks_uri": format!("{address}/certs")
            }))
        });
        let keys = warp::path!("certs").map(move || {
            state.asked.fetch_add(1, Ordering::SeqCst);
            if state.down.load(Ordering::SeqCst) {
                return warp::reply::json(&"try again later");
            }
            let ids = state.key_ids.lock().unwrap().clone();
            warp::reply::json(&json!({ "keys": ids.iter().map(|id| key(id)).collect::<Vec<_>>() }))
        });
        tokio::spawn(warp::serve(configuration.or(keys)).incoming(listener).run());
        (google, turn)
    }

    fn times_asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

fn key(id: &str) -> serde_json::Value {
    json!({ "kid": id, "e": "AQAB", "n": "AQAB", "kty": "RSA", "use": "sig", "alg": "RS256" })
}

fn known(ids: &[&str]) -> JWKSet {
    let keys: Vec<_> = ids.iter().map(|id| key(id)).collect();
    serde_json::from_value(json!({ "keys": keys })).unwrap()
}

fn ids(keys: &JWKSet) -> Vec<&str> {
    keys.keys.iter().map(|key| key.kid.as_str()).collect()
}

fn signed_with(key_id: &str) -> String {
    let header = json!({ "alg": "RS256", "typ": "JWT", "kid": key_id }).to_string();
    format!("Bearer {}.e30.AAAA", URL_SAFE_NO_PAD.encode(header))
}

#[tokio::test]
async fn m12_a_key_that_is_not_known_yet_is_fetched_but_not_over_and_over() {
    let (google, _turn) = Google::start(&["old", "new"]).await;
    let keys = LoginKeys::new(known(&["old"]), LONG);

    assert_eq!(ids(&keys.for_token(&signed_with("old")).await), ["old"]);
    assert_eq!(google.times_asked(), 0, "asked for a key it has");

    let both = ["old", "new"];
    let token = signed_with("new");
    let together = tokio::join!(
        keys.for_token(&token),
        keys.for_token(&token),
        keys.for_token(&token)
    );
    for found in [together.0, together.1, together.2] {
        assert_eq!(ids(&found), both);
    }
    assert_eq!(google.times_asked(), 1);

    for made_up in ["a", "b", "c"] {
        assert_eq!(ids(&keys.for_token(&signed_with(made_up)).await), both);
    }
    keys.for_token("Bearer nonsense").await;
    assert_eq!(google.times_asked(), 1, "a visitor can make us ask Google");
}

#[tokio::test]
async fn m12_keys_are_asked_for_again_soon_after_a_failed_start() {
    let (google, _turn) = Google::start(&["new"]).await;
    google.down.store(true, Ordering::SeqCst);
    let keys = Arc::new(LoginKeys::new(known(&[]), LONG));
    let background = keys.clone();
    let task =
        tokio::spawn(async move { background.keep_fresh(Duration::from_millis(10), LONG).await });

    let soon = |done: Box<dyn Fn() -> bool>| async move {
        for _ in 0..500 {
            if done() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("nothing happened in 5 seconds");
    };
    let counting = google.clone();
    soon(Box::new(move || counting.times_asked() >= 2)).await;
    google.down.store(false, Ordering::SeqCst);
    let before = google.times_asked();
    let counting = google.clone();
    soon(Box::new(move || counting.times_asked() > before)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ids(&keys.current().await), ["new"]);
    assert_eq!(google.times_asked(), before + 1, "kept asking");
    task.abort();
}

#[tokio::test]
async fn m12_a_failed_or_empty_answer_keeps_the_keys_we_have() {
    let (google, _turn) = Google::start(&[]).await;
    let keys = LoginKeys::new(known(&["old"]), Duration::ZERO);
    for down in [false, true] {
        google.down.store(down, Ordering::SeqCst);
        assert_eq!(ids(&keys.for_token(&signed_with("new")).await), ["old"]);
    }
    assert_eq!(google.times_asked(), 2);
}

#[tokio::test]
async fn m11_missing_sign_in_settings_refuse_the_token_instead_of_crashing() {
    let _turn = TURN.lock().await;
    for missing in ["OAUTH_DOMAIN", "OAUTH_AUDIENCE"] {
        std::env::set_var("OAUTH_DOMAIN", "https://accounts.example.com");
        std::env::set_var("OAUTH_AUDIENCE", "shop");
        std::env::remove_var("OAUTH_AUDIANCE");
        std::env::remove_var(missing);
        let error = validate_token(&signed_with("old"), &known(&["old"])).unwrap_err();
        assert!(format!("{error:?}").contains(missing), "{error:?}");
    }
}
