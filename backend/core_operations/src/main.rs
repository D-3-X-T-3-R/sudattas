use core_db_entities::get_db;
use core_operations::{
    check_auth,
    handlers::app_settings::get_abandoned_cart_settings,
    procedures::{
        abandoned_cart::enqueue_abandoned_cart_events,
        cancel_pending_logistics::process_cancel_pending_logistics,
        courier_follow_up::{alert_about_stuck_parcels, check_parcels},
        create_shipments_after_cancel_window::process_create_shipments_after_cancel_window,
        outbox_worker::process_pending_outbox_events,
        refund_attempts_worker::process_refund_attempts,
        stale_order_expiry::expire_stale_pending_orders,
    },
    workers::supervise,
    MyGRPCServices,
};
use dotenvy::dotenv;
use proto::proto::core::grpc_services_server::GrpcServicesServer;
use sea_orm::{ConnectionTrait, DbBackend, Statement};
use std::time::Duration;
use tonic::transport::Server;
use tracing_subscriber::{fmt::format::FmtSpan, EnvFilter};
use warp::Filter;
mod startup_config;

pub mod order_state_machine {
    pub use core_operations::order_state_machine::*;
}
pub use core_operations::auth;
pub use core_operations::observability;

async fn query_count(
    db: &core_db_entities::CoreDatabaseConnection,
    sql: &str,
) -> Result<f64, sea_orm::DbErr> {
    let row = db
        .query_one_raw(Statement::from_string(DbBackend::MySql, sql.to_string()))
        .await?;
    Ok(row
        .and_then(|r| r.try_get::<i64>("", "count").ok())
        .unwrap_or_default() as f64)
}

async fn refresh_backlog_metrics(db: &core_db_entities::CoreDatabaseConnection) {
    let stuck_pending = query_count(
        db,
        "SELECT COUNT(*) AS count FROM Orders o JOIN OrderStatus s ON s.StatusID = o.StatusID WHERE s.StatusName IN ('active_sale','pending') AND o.updated_at < (UTC_TIMESTAMP() - INTERVAL 15 MINUTE)",
    )
    .await
    .unwrap_or(0.0);
    observability::record_stuck_pending_orders_gauge(stuck_pending);

    let cancel_pending = query_count(
        db,
        "SELECT COUNT(*) AS count FROM Orders o JOIN OrderStatus s ON s.StatusID = o.StatusID WHERE s.StatusName = 'cancel_pending_logistics'",
    )
    .await
    .unwrap_or(0.0);
    observability::record_cancel_pending_logistics_backlog_gauge(cancel_pending);

    let refund_failed_orders = query_count(
        db,
        "SELECT COUNT(*) AS count FROM Orders WHERE refund_settlement_status = 'refund_failed'",
    )
    .await
    .unwrap_or(0.0);
    observability::record_refund_failed_orders_gauge(refund_failed_orders);

    let outbox_backlog = query_count(
        db,
        "SELECT COUNT(*) AS count FROM OutboxEvents WHERE status = 'pending'",
    )
    .await
    .unwrap_or(0.0);
    observability::record_outbox_backlog_gauge(outbox_backlog);
    let outbox_pending_max_age = query_count(
        db,
        "SELECT COALESCE(MAX(TIMESTAMPDIFF(SECOND, created_at, UTC_TIMESTAMP())), 0) AS count FROM OutboxEvents WHERE status = 'pending'",
    )
    .await
    .unwrap_or(0.0);
    observability::record_outbox_pending_max_age_seconds_gauge(outbox_pending_max_age);
    let outbox_retry_backlog = query_count(
        db,
        "SELECT COUNT(*) AS count FROM OutboxEvents WHERE status = 'pending' AND published_at IS NOT NULL",
    )
    .await
    .unwrap_or(0.0);
    observability::record_outbox_retry_backlog_gauge(outbox_retry_backlog);

    let webhook_failed_backlog = query_count(
        db,
        "SELECT COUNT(*) AS count FROM WebhookEvents WHERE status IN ('failed','needs_review')",
    )
    .await
    .unwrap_or(0.0);
    observability::record_webhook_failed_backlog_gauge(webhook_failed_backlog);
    let webhook_pending_max_age = query_count(
        db,
        "SELECT COALESCE(MAX(TIMESTAMPDIFF(SECOND, received_at, UTC_TIMESTAMP())), 0) AS count FROM WebhookEvents WHERE status = 'pending'",
    )
    .await
    .unwrap_or(0.0);
    observability::record_webhook_pending_max_age_seconds_gauge(webhook_pending_max_age);

    let refund_attempts_stuck = query_count(
        db,
        "SELECT COUNT(*) AS count FROM RefundAttempts WHERE status IN ('pending_external','submitted','submitting') AND created_at < (UTC_TIMESTAMP() - INTERVAL 15 MINUTE)",
    )
    .await
    .unwrap_or(0.0);
    observability::record_refund_attempts_stuck_gauge(refund_attempts_stuck);

    let shipments_retry_backlog = query_count(
        db,
        "SELECT COUNT(*) AS count FROM Shipments WHERE logistics_status IN ('booking_failed','pickup_pending','booking_persist_pending','cancel_pending_logistics','cancel_requested','cancel_persist_pending')",
    )
    .await
    .unwrap_or(0.0);
    observability::record_shipments_retry_backlog_gauge(shipments_retry_backlog);

    let stuck_intents = query_count(
        db,
        "SELECT COUNT(*) AS count FROM PaymentIntents WHERE status IN ('pending','client_verified','needs_review') AND expires_at < UTC_TIMESTAMP()",
    )
    .await
    .unwrap_or(0.0);
    observability::record_stuck_payment_intents_gauge(stuck_intents);

    let stale_idempotency_pending = query_count(
        db,
        "SELECT COUNT(*) AS count FROM IdempotencyKeys WHERE status = 'pending' AND created_at < (UTC_TIMESTAMP() - INTERVAL 15 MINUTE)",
    )
    .await
    .unwrap_or(0.0);
    observability::record_stale_idempotency_pending_gauge(stale_idempotency_pending);
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    tracing_subscriber::fmt()
        .with_level(true)
        .with_env_filter(EnvFilter::from_default_env())
        .with_file(true)
        .with_line_number(true)
        .with_thread_ids(true)
        .with_target(false)
        .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
        .json()
        .init();

    let startup = startup_config::StartupConfig::from_env()
        .map_err(|e| format!("invalid startup environment: {e}"))?;

    // P1 Observability: install Prometheus recorder so core_operations::metrics record to it.
    let prom_handle = metrics_exporter_prometheus::PrometheusBuilder::new()
        .install_recorder()
        .expect("Prometheus metrics recorder");

    // One shared connection pool for the whole process: the gRPC service, every
    // background worker, and the readiness check below all clone this same `Arc`
    // instead of each independently calling `get_db()` and opening its own pool
    // (previously up to 6x DB_MAX_CONNECTIONS worth of pools for one process).
    let shared_db = std::sync::Arc::new(
        get_db()
            .await
            .map_err(|e| format!("database connect failed: {e}"))?,
    );

    core_operations::business_settings::initialize(shared_db.as_ref())
        .await
        .map_err(|e| format!("business settings initialization failed: {e}"))?;
    let settings_db = shared_db.clone();
    supervise("business_settings_refresh", move || {
        let settings_db = settings_db.clone();
        async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                match core_operations::business_settings::load(settings_db.as_ref()).await {
                    Ok(settings) => core_operations::business_settings::publish(settings),
                    Err(error) => log::warn!(
                        "business settings refresh failed; retaining last saved settings: {error}"
                    ),
                }
            }
        }
    });

    let metrics_addr = startup.grpc_metrics_addr;
    let metrics_route = warp::get()
        .and(warp::path(String::from("metrics")))
        .and(warp::path::end())
        .map(move || {
            let body = prom_handle.render();
            warp::reply::with_header(body, "content-type", "text/plain; charset=utf-8")
        });
    let health_route = warp::get()
        .and(warp::path(String::from("healthz")))
        .and(warp::path::end())
        .map(|| {
            // Containers wait for `/ready` or the port, so a failing worker cannot close the shop.
            let failing = core_operations::workers::failing();
            if failing.is_empty() {
                return warp::reply::with_status(String::from("ok"), warp::http::StatusCode::OK);
            }
            warp::reply::with_status(
                format!("workers stopped recently: {}", failing.join(", ")),
                warp::http::StatusCode::SERVICE_UNAVAILABLE,
            )
        });
    let readiness_db = shared_db.clone();
    let readiness_route = warp::get()
        .and(warp::path(String::from("ready")))
        .and(warp::path::end())
        .and_then(move || {
            let db = readiness_db.clone();
            async move {
                match db.ping().await {
                    Ok(()) => Ok(warp::reply::with_status(
                        String::from("ready"),
                        warp::http::StatusCode::OK,
                    )),
                    Err(e) => {
                        log::warn!("readiness check failed: DB ping error: {e}");
                        Ok::<_, std::convert::Infallible>(warp::reply::with_status(
                            String::from("database unavailable"),
                            warp::http::StatusCode::SERVICE_UNAVAILABLE,
                        ))
                    }
                }
            }
        });
    let routes = metrics_route.or(health_route).or(readiness_route);
    supervise("metrics_health_server", move || {
        let routes = routes.clone();
        async move { warp::serve(routes).run(metrics_addr).await }
    });

    let addr = startup.grpc_server_addr;
    let mut service = MyGRPCServices::default();
    service
        .init(shared_db.clone())
        .await
        .map_err(|e| format!("service initialization failed: {}", e.message()))?;

    // Runs in the existing backend process after deployment, not a new service.
    // Authenticated inbox failures must have a working retry consumer before ACK.
    {
        let db = shared_db.clone();
        supervise("commerce_reconciliation", move || {
            let db = db.clone();
            async move {
                loop {
                    if let Err(e) =
                        core_operations::procedures::commerce_reconciliation::process(&db).await
                    {
                        tracing::error!(error=%e,"commerce reconciliation pass failed");
                    }
                    tokio::time::sleep(Duration::from_secs(60)).await;
                }
            }
        });
    }

    let outbox_disabled = std::env::var("OUTBOX_DISABLE_WORKER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !outbox_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("OUTBOX_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(30);
        let batch_limit: u64 = std::env::var("OUTBOX_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(50);

        log::info!(
            "outbox worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );

        supervise("outbox", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                loop {
                    interval.tick().await;
                    match process_pending_outbox_events(&db, batch_limit).await {
                        Ok(n) if n > 0 => {
                            log::info!("outbox worker: processed {n} pending event(s)");
                        }
                        Ok(_) => {}
                        Err(e) => {
                            observability::record_outbox_worker_failure_total();
                            log::warn!(
                                "outbox worker: batch failed (events stay Pending for retry): {}",
                                e.message()
                            );
                        }
                    }
                    refresh_backlog_metrics(&db).await;
                }
            }
        });
    } else {
        log::info!("outbox worker: disabled via OUTBOX_DISABLE_WORKER");
    }

    let stale_order_expiry_disabled = std::env::var("STALE_ORDER_EXPIRY_DISABLE_WORKER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !stale_order_expiry_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("STALE_ORDER_EXPIRY_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(60);
        let batch_limit = std::env::var("STALE_ORDER_EXPIRY_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(25);

        log::info!(
            "stale order expiry worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );

        supervise("stale_order_expiry", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                loop {
                    interval.tick().await;
                    match expire_stale_pending_orders(&db, batch_limit).await {
                        Ok(n) if n > 0 => {
                            log::info!(
                                "stale order expiry worker: expired {n} stale pending order(s)"
                            );
                        }
                        Ok(_) => {}
                        Err(e) => {
                            observability::record_stale_order_expiry_failure_total();
                            log::warn!("stale order expiry worker: batch failed: {}", e.message());
                        }
                    }
                    refresh_backlog_metrics(&db).await;
                }
            }
        });
    } else {
        log::info!("stale order expiry worker: disabled via STALE_ORDER_EXPIRY_DISABLE_WORKER");
    }

    let cancel_pending_disabled = std::env::var("CANCEL_PENDING_LOGISTICS_DISABLE_WORKER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !cancel_pending_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("CANCEL_PENDING_LOGISTICS_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(90);
        let batch_limit = std::env::var("CANCEL_PENDING_LOGISTICS_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(25);
        log::info!(
            "cancel pending logistics worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );
        supervise("cancel_pending_logistics", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                loop {
                    interval.tick().await;
                    match process_cancel_pending_logistics(&db, batch_limit).await {
                        Ok(n) if n > 0 => {
                            log::info!(
                                "cancel pending logistics worker: processed {n} retry candidate(s)"
                            );
                        }
                        Ok(_) => {}
                        Err(e) => {
                            observability::record_cancel_pending_logistics_failure_total();
                            log::warn!(
                                "cancel pending logistics worker: batch failed: {}",
                                e.message()
                            );
                        }
                    }
                    refresh_backlog_metrics(&db).await;
                }
            }
        });
    } else {
        log::info!(
            "cancel pending logistics worker: disabled via CANCEL_PENDING_LOGISTICS_DISABLE_WORKER"
        );
    }

    let delayed_shipment_worker_disabled =
        std::env::var("DELAYED_SHIPMENT_CREATION_DISABLE_WORKER")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
    if !delayed_shipment_worker_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("DELAYED_SHIPMENT_CREATION_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(60);
        let batch_limit = std::env::var("DELAYED_SHIPMENT_CREATION_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(25);
        log::info!(
            "delayed shipment creation worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );
        supervise("delayed_shipment_creation", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                loop {
                    interval.tick().await;
                    match process_create_shipments_after_cancel_window(&db, batch_limit).await {
                        Ok(n) if n > 0 => {
                            log::info!("delayed shipment creation worker: created {n} shipment(s)");
                        }
                        Ok(_) => {}
                        Err(e) => {
                            observability::record_shiprocket_booking_failure_total(
                                "delayed_shipment_worker",
                            );
                            log::warn!(
                                "delayed shipment creation worker: batch failed: {}",
                                e.message()
                            );
                        }
                    }
                    refresh_backlog_metrics(&db).await;
                }
            }
        });
    } else {
        log::info!(
            "delayed shipment creation worker: disabled via DELAYED_SHIPMENT_CREATION_DISABLE_WORKER"
        );
    }

    let courier_follow_up_disabled = std::env::var("COURIER_FOLLOW_UP_DISABLE_WORKER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !courier_follow_up_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("COURIER_FOLLOW_UP_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(3600);
        let batch_limit = std::env::var("COURIER_FOLLOW_UP_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(100);
        log::info!(
            "courier follow-up worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );
        supervise("courier_follow_up", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                let mut checked_up_to = 0;
                loop {
                    interval.tick().await;
                    match check_parcels(&db, checked_up_to, batch_limit).await {
                        Ok(next) => checked_up_to = next,
                        Err(e) => {
                            log::warn!("courier follow-up worker: check failed: {}", e.message());
                        }
                    }
                    match alert_about_stuck_parcels(&db).await {
                        Ok(n) if n > 0 => {
                            log::info!("courier follow-up worker: reported {n} stuck parcel(s)");
                        }
                        Ok(_) => {}
                        Err(e) => {
                            log::warn!("courier follow-up worker: alerts failed: {}", e.message());
                        }
                    }
                }
            }
        });
    } else {
        log::info!("courier follow-up worker: disabled via COURIER_FOLLOW_UP_DISABLE_WORKER");
    }

    let refund_worker_disabled = std::env::var("REFUND_ATTEMPTS_DISABLE_WORKER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !refund_worker_disabled {
        let db = shared_db.clone();
        let poll_sec = std::env::var("REFUND_ATTEMPTS_POLL_INTERVAL_SEC")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(30);
        let batch_limit = std::env::var("REFUND_ATTEMPTS_BATCH_LIMIT")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(25);
        log::info!(
            "refund attempts worker: background task started (poll_interval_sec={poll_sec}, batch_limit={batch_limit})"
        );
        supervise("refund_attempts", move || {
            let db = db.clone();
            async move {
                let mut interval = tokio::time::interval(Duration::from_secs(poll_sec));
                loop {
                    interval.tick().await;
                    match process_refund_attempts(&db, batch_limit).await {
                        Ok(n) if n > 0 => {
                            log::info!("refund attempts worker: processed {n} refund attempt(s)");
                        }
                        Ok(_) => {}
                        Err(e) => {
                            observability::record_refund_failure_total("worker_error");
                            log::warn!("refund attempts worker: batch failed: {}", e.message());
                        }
                    }
                    refresh_backlog_metrics(&db).await;
                }
            }
        });
    } else {
        log::info!("refund attempts worker: disabled via REFUND_ATTEMPTS_DISABLE_WORKER");
    }

    // Closes a real gap: enqueueAbandonedCart / enqueue_abandoned_cart_events (the template +
    // outbox delivery path were already built and tested) had no caller anywhere — no cart was
    // ever actually flagged as abandoned, no matter how long it sat. This is that trigger.
    //
    // Settings (enabled / delay_hours / poll_interval_sec) are re-read from AppSettings on
    // every cycle rather than once at startup, so an admin changing them on the Settings page
    // takes effect on the next tick — no restart needed. Env vars (ABANDONED_CART_*) remain the
    // fallback default for whichever of these an admin has never actually set.
    {
        let db = shared_db.clone();
        log::info!("abandoned cart worker: background task started (settings loaded from AppSettings, env-var defaults as fallback)");
        supervise("abandoned_cart", move || {
            let db = db.clone();
            async move {
                loop {
                    let settings = match get_abandoned_cart_settings(db.as_ref()).await {
                        Ok(s) => s,
                        Err(e) => {
                            log::warn!(
                            "abandoned cart worker: failed to load settings, retrying in 60s: {}",
                            e.message()
                        );
                            tokio::time::sleep(Duration::from_secs(60)).await;
                            continue;
                        }
                    };
                    tokio::time::sleep(Duration::from_secs(settings.poll_interval_sec as u64))
                        .await;
                    if !settings.enabled {
                        continue;
                    }
                    match enqueue_abandoned_cart_events(&db, settings.delay_hours).await {
                        Ok(n) if n > 0 => {
                            log::info!(
                                "abandoned cart worker: enqueued {n} abandoned-cart email(s)"
                            );
                        }
                        Ok(_) => {}
                        Err(e) => {
                            log::warn!("abandoned cart worker: sweep failed: {}", e.message());
                        }
                    }
                }
            }
        });
    }

    Server::builder()
        .add_service(GrpcServicesServer::with_interceptor(service, check_auth))
        .serve_with_shutdown(addr, async {
            let ctrl_c = tokio::signal::ctrl_c();
            #[cfg(unix)]
            {
                let mut terminate =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("failed to install SIGTERM handler");
                tokio::select! {
                    _ = ctrl_c => {}
                    _ = terminate.recv() => {}
                }
            }
            #[cfg(not(unix))]
            {
                let _ = ctrl_c.await;
            }
            log::info!("core_operations shutdown signal received");
        })
        .await?;

    Ok(())
}
