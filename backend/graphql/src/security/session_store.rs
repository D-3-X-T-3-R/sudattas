//! The Redis connection behind guest sessions, shared by all requests.

use redis::aio::MultiplexedConnection;
use redis::{Client, RedisResult};
use std::future::Future;
use std::time::Duration;
use tokio::sync::Mutex;

/// Longest wait for Redis, including connecting to it.
const TIMEOUT: Duration = Duration::from_secs(2);

pub struct SessionStore {
    client: Client,
    connection: Mutex<Option<MultiplexedConnection>>,
}

impl SessionStore {
    pub fn new(redis_url: &str) -> Result<Self, String> {
        Ok(Self {
            client: Client::open(redis_url).map_err(|e| format!("Redis client error: {e}"))?,
            connection: Mutex::new(None),
        })
    }

    /// Runs one command on the shared connection. After a failure the next call connects again.
    pub(super) async fn run<T, F, Fut>(&self, command: F) -> Result<T, String>
    where
        F: FnOnce(MultiplexedConnection) -> Fut,
        Fut: Future<Output = RedisResult<T>>,
    {
        let result = tokio::time::timeout(TIMEOUT, async {
            let connection = self.connect().await?;
            command(connection).await
        })
        .await;
        let error = match result {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(e)) => format!("Redis error: {e}"),
            Err(_) => "Redis did not answer in time".to_string(),
        };
        *self.connection.lock().await = None;
        Err(error)
    }

    async fn connect(&self) -> RedisResult<MultiplexedConnection> {
        let mut shared = self.connection.lock().await;
        if let Some(connection) = shared.as_ref() {
            return Ok(connection.clone());
        }
        let connection = self.client.get_multiplexed_async_connection().await?;
        *shared = Some(connection.clone());
        Ok(connection)
    }
}
