//! Create a guest session in Redis for storefront cart (no login).
//! The session ID can be sent as X-Session-Id; session_validator expects value = user_id string (we use "0" for guest).

use super::session_store::SessionStore;
use redis::AsyncCommands;
use uuid::Uuid;

const GUEST_USER_ID: &str = "0";
const SESSION_TTL_SECS: u64 = 30 * 24 * 60 * 60; // 30 days

/// Create a guest session in Redis. Returns the session ID to send as X-Session-Id.
pub async fn create_guest_session(store: &SessionStore) -> Result<String, String> {
    let session_id = Uuid::new_v4().to_string();
    let key = format!("session:{session_id}");

    store
        .run(|mut conn| async move {
            conn.set_ex::<_, _, ()>(&key, GUEST_USER_ID, SESSION_TTL_SECS)
                .await
        })
        .await?;

    Ok(session_id)
}
