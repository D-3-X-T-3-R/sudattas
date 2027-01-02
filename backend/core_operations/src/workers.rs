//! Keeps the background workers running.
use std::collections::BTreeMap;
use std::future::Future;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

const FIRST_WAIT: Duration = Duration::from_secs(5);
const LONGEST_WAIT: Duration = Duration::from_secs(300);
/// A worker that ran this long starts over with the shortest wait.
const STEADY_AFTER: Duration = Duration::from_secs(600);

/// When each worker last stopped.
static STOPPED: Mutex<BTreeMap<&'static str, Instant>> = Mutex::new(BTreeMap::new());

fn stopped() -> MutexGuard<'static, BTreeMap<&'static str, Instant>> {
    STOPPED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The workers that stopped in the last ten minutes. Empty when all is well.
pub fn failing() -> Vec<&'static str> {
    stopped()
        .iter()
        .filter(|(_, at)| at.elapsed() < STEADY_AFTER)
        .map(|(name, _)| *name)
        .collect()
}

/// Runs a worker for as long as the process lives. If it crashes or ends, it is started again
/// after a wait that grows while it keeps failing.
pub fn supervise<F, Fut>(name: &'static str, worker: F) -> JoinHandle<()>
where
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    supervise_from(name, FIRST_WAIT, worker)
}

fn supervise_from<F, Fut>(name: &'static str, first_wait: Duration, worker: F) -> JoinHandle<()>
where
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(async move {
        let mut wait = first_wait;
        loop {
            let started = Instant::now();
            let reason = match tokio::spawn(worker()).await {
                Ok(()) => "it ended by itself".to_string(),
                Err(e) if e.is_cancelled() => return, // The process is shutting down.
                Err(e) => e.to_string(),
            };
            if started.elapsed() >= STEADY_AFTER {
                wait = first_wait;
            }
            stopped().insert(name, Instant::now());
            crate::observability::record_worker_died_total(name);
            tracing::error!(
                worker = name,
                reason,
                ?wait,
                "background worker stopped; restarting it"
            );
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// Runs a worker whose first two runs end like this, and returns whether a third one started.
    async fn is_restarted(name: &'static str, end: fn()) -> bool {
        let runs = Arc::new(AtomicU32::new(0));
        let (third_run, mut started) = tokio::sync::mpsc::unbounded_channel();
        let supervisor = supervise_from(name, Duration::from_millis(1), move || {
            let run = runs.fetch_add(1, Ordering::SeqCst);
            let third_run = third_run.clone();
            async move {
                if run < 2 {
                    return end();
                }
                let _ = third_run.send(());
                std::future::pending::<()>().await;
            }
        });
        let restarted = tokio::time::timeout(Duration::from_secs(5), started.recv()).await;
        supervisor.abort();
        matches!(restarted, Ok(Some(())))
    }

    #[tokio::test]
    async fn a_crashed_worker_is_started_again_and_reported() {
        assert!(is_restarted("test_crashing", || panic!("fixture crash")).await);
        assert!(failing().contains(&"test_crashing"));
        assert!(!failing().contains(&"test_never_started"));
    }

    #[tokio::test]
    async fn a_worker_that_simply_ends_is_started_again() {
        assert!(is_restarted("test_ending", || ()).await);
    }
}
