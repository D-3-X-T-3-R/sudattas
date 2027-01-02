//! M4: guest requests share one Redis connection and never wait for a stuck Redis.

use graphql::security::{
    guest_session::create_guest_session, session_store::SessionStore,
    session_validator::validate_session,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A stand-in for Redis that knows one guest session, and counts its connections.
async fn redis(answers: bool) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("redis://{}", listener.local_addr().unwrap());
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let mut buffer = [0; 4096];
                while let Ok(read @ 1..) = socket.read(&mut buffer).await {
                    let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
                    for command in request.split('*').skip(1).filter(|_| answers) {
                        let reply = if command.contains("\r\nGET\r\n") {
                            "$1\r\n0\r\n"
                        } else {
                            "+OK\r\n"
                        };
                        socket.write_all(reply.as_bytes()).await.unwrap();
                    }
                }
            });
        }
    });
    (url, connections)
}

#[tokio::test]
async fn guests_share_one_connection() {
    let (url, connections) = redis(true).await;
    let store = SessionStore::new(&url).unwrap();
    for _ in 0..3 {
        let session = create_guest_session(&store).await.unwrap();
        assert_eq!(validate_session(&session, &store).await.unwrap(), "0");
    }
    assert_eq!(connections.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_stuck_redis_does_not_hang_guests() {
    let (url, _) = redis(false).await;
    let store = SessionStore::new(&url).unwrap();
    let answer = tokio::time::timeout(Duration::from_secs(5), create_guest_session(&store)).await;
    assert!(answer.expect("still waiting for Redis").is_err());
}
