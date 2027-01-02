//! P1 Notification delivery: load outbox payload, render email, send via provider (log or Resend).
//! Returns Ok on skip (missing order / no email) so stale outbox rows do not retry forever.
//! Returns Err on transport failure so the worker leaves the event Pending for retry.

use crate::handlers::invoices::make_invoice;
use crate::handlers::outbox::{
    ABANDONED_CART, ADMIN_ORDER_EMAIL, ADMIN_ORDER_PUSH, DELIVERED, INVOICE_GENERATED,
    INVOICE_REQUESTED, ORDER_PLACED, PAYMENT_CAPTURED, REFUNDED, SHIPPED,
};
use crate::notifications::admin_alert::{
    admin_notify_emails, build_admin_email, build_notice_email, ntfy_topic, send_ntfy,
    send_ntfy_notice, AdminAlert,
};
use crate::notifications::email_provider::{
    send_transactional_email, send_transactional_email_with_attachments, EmailAttachment,
};
use crate::notifications::order_mail::{
    build_abandoned_cart_email, build_delivered_email, build_payment_captured_email,
    build_refunded_email, build_shipped_email, load_order_mail_snapshot,
    parse_abandoned_cart_email, parse_payload_order_id, OrderMailSnapshot,
};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use core_db_entities::entity::{invoices, outbox_events};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use tonic::Status;
use tracing::{info, warn};

/// Deliver one outbox event. No transaction is held during HTTP calls.
/// Set env `OUTBOX_DELIVER_FAIL=1` to simulate delivery failure (for retry-path tests). Release builds
/// ignore it.
pub async fn deliver_event(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<(), Status> {
    if cfg!(debug_assertions) && std::env::var("OUTBOX_DELIVER_FAIL").as_deref() == Ok("1") {
        return Err(Status::internal("simulated delivery failure for test"));
    }

    match event.event_type.as_str() {
        // Confirmation email is sent on PaymentCaptured (paid), not when the order row is created.
        ORDER_PLACED => {
            info!(
                event_id = event.event_id,
                "outbox: OrderPlaced skipped (no email); use PaymentCaptured after successful payment"
            );
            Ok(())
        }
        PAYMENT_CAPTURED => deliver_order_typed(db, event, OrderEmailKind::PaymentCaptured).await,
        SHIPPED => deliver_order_typed(db, event, OrderEmailKind::Shipped).await,
        DELIVERED => deliver_order_typed(db, event, OrderEmailKind::Delivered).await,
        REFUNDED => deliver_order_typed(db, event, OrderEmailKind::Refunded).await,
        INVOICE_GENERATED => deliver_invoice_generated(db, event).await,
        INVOICE_REQUESTED => deliver_invoice_requested(db, event).await,
        ABANDONED_CART => deliver_abandoned_cart(event).await,
        ADMIN_ORDER_EMAIL => deliver_admin_order_email(db, event).await,
        ADMIN_ORDER_PUSH => deliver_admin_order_push(db, event).await,
        other => {
            info!(
                event_type = other,
                event_id = event.event_id,
                "outbox: no template for event type; marking ok without send"
            );
            Ok(())
        }
    }
}

#[derive(Clone, Copy)]
enum OrderEmailKind {
    PaymentCaptured,
    Shipped,
    Delivered,
    Refunded,
}

async fn deliver_order_typed(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
    kind: OrderEmailKind,
) -> Result<(), Status> {
    let Some(order_id) = parse_payload_order_id(&event.payload) else {
        warn!(
            event_id = event.event_id,
            event_type = %event.event_type,
            "outbox: missing order_id in payload; skip"
        );
        return Ok(());
    };

    let Some(snap) = load_order_mail_snapshot(db, order_id).await? else {
        warn!(
            event_id = event.event_id,
            order_id, "outbox: order or user not found; skip email"
        );
        return Ok(());
    };

    let (subject, text, html) = match kind {
        OrderEmailKind::PaymentCaptured => build_payment_captured_email(&snap),
        OrderEmailKind::Shipped => build_shipped_email(&snap),
        OrderEmailKind::Delivered => build_delivered_email(&snap),
        OrderEmailKind::Refunded => build_refunded_email(&snap),
    };

    // The order-received email doubles as the invoice email — attach the PDF here instead of
    // InvoiceGenerated sending its own separate email (see deliver_invoice_generated's doc
    // comment). It is made here if its own InvoiceRequested job has not run yet. If it cannot
    // be made, the confirmation goes out without it: that job keeps trying.
    if matches!(kind, OrderEmailKind::PaymentCaptured) {
        if let Err(error) = make_invoice(db, order_id, "payment_captured").await {
            warn!(
                order_id,
                error = %error.message(),
                "outbox: invoice not ready; sending confirmation without attachment"
            );
        }
        if let Some(attachment) = load_invoice_attachment(db, order_id).await? {
            return send_transactional_email_with_attachments(
                &snap.customer_email,
                &subject,
                &text,
                &html,
                &[attachment],
            )
            .await;
        }
    }

    send_transactional_email(&snap.customer_email, &subject, &text, &html).await
}

/// Load an order's invoice PDF as an email attachment, if one exists and decodes cleanly.
/// Returns `Ok(None)` (not an error) for any of "no invoice yet" / "malformed payload" — those
/// are reasons to send the confirmation without an attachment, not to fail delivery outright.
async fn load_invoice_attachment(
    db: &DatabaseConnection,
    order_id: i64,
) -> Result<Option<EmailAttachment>, Status> {
    let Some(invoice) = invoices::Entity::find()
        .filter(invoices::Column::OrderId.eq(order_id))
        .one(db)
        .await
        .map_err(|e| Status::internal(e.to_string()))?
    else {
        return Ok(None);
    };

    let Ok(pdf_bytes) = BASE64_STANDARD.decode(invoice.pdf_blob.as_bytes()) else {
        warn!(
            order_id,
            "outbox: invoice PDF payload decode failed; sending confirmation without attachment"
        );
        return Ok(None);
    };
    if !pdf_bytes.starts_with(b"%PDF-") {
        warn!(
            order_id,
            "outbox: invoice PDF payload malformed; sending confirmation without attachment"
        );
        return Ok(None);
    }

    Ok(Some(EmailAttachment {
        filename: format!("Invoice_{}.pdf", invoice.invoice_number),
        content_base64: BASE64_STANDARD.encode(&pdf_bytes),
        mime_type: "application/pdf".to_string(),
    }))
}

/// Makes the invoice of an order that was just paid or placed.
async fn deliver_invoice_requested(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<(), Status> {
    let Some(order_id) = parse_payload_order_id(&event.payload) else {
        return Err(Status::internal("the invoice request has no order id"));
    };
    let trigger = event.payload["trigger"].as_str().unwrap_or("requested");
    make_invoice(db, order_id, trigger).await
}

async fn deliver_abandoned_cart(event: &outbox_events::Model) -> Result<(), Status> {
    let Some(to) = parse_abandoned_cart_email(&event.payload) else {
        warn!(
            event_id = event.event_id,
            "outbox: AbandonedCart missing email; skip"
        );
        return Ok(());
    };
    let name = "there";
    let (subject, text, html) = build_abandoned_cart_email(name);
    send_transactional_email(&to, &subject, &text, &html).await
}

/// Admin alert email to the address in the event. Events queued before each address got its own
/// go to every saved recipient, and are not repeated once one of them has it.
async fn deliver_admin_order_email(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<(), Status> {
    let recipients = match event.payload.get("to").and_then(|to| to.as_str()) {
        Some(to) => vec![to.to_string()],
        None => admin_notify_emails(),
    };
    if recipients.is_empty() {
        info!(
            event_id = event.event_id,
            "outbox: AdminOrderEmail skipped (no notification recipients configured)"
        );
        return Ok(());
    }
    let (subject, text, html) = match build_notice_email(&event.payload) {
        Some(notice) => notice,
        None => {
            let Some(snap) = load_admin_alert_snapshot(db, event).await? else {
                return Ok(());
            };
            build_admin_email(&snap, &AdminAlert::from_payload(&event.payload))
        }
    };
    let mut delivered = false;
    let mut failure = None;
    for to in &recipients {
        match send_transactional_email(to, &subject, &text, &html).await {
            Ok(()) => delivered = true,
            Err(e) => {
                warn!(event_id = event.event_id, error = %e.message(), "outbox: an admin address refused the alert");
                failure = Some(e);
            }
        }
    }
    match failure {
        Some(e) if !delivered => Err(e),
        _ => Ok(()),
    }
}

/// Admin alert push via ntfy; skipped when `NTFY_TOPIC` is unset.
async fn deliver_admin_order_push(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<(), Status> {
    let Some(topic) = ntfy_topic() else {
        info!(
            event_id = event.event_id,
            "outbox: AdminOrderPush skipped (NTFY_TOPIC not set)"
        );
        return Ok(());
    };
    if send_ntfy_notice(&topic, &event.payload).await? {
        return Ok(());
    }
    let Some(snap) = load_admin_alert_snapshot(db, event).await? else {
        return Ok(());
    };
    send_ntfy(&topic, &snap, &AdminAlert::from_payload(&event.payload)).await
}

async fn load_admin_alert_snapshot(
    db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<Option<OrderMailSnapshot>, Status> {
    let Some(order_id) = parse_payload_order_id(&event.payload) else {
        warn!(
            event_id = event.event_id,
            event_type = %event.event_type,
            "outbox: missing order_id in payload; skip admin alert"
        );
        return Ok(None);
    };
    let snap = load_order_mail_snapshot(db, order_id).await?;
    if snap.is_none() {
        warn!(
            event_id = event.event_id,
            order_id, "outbox: order or user not found; skip admin alert"
        );
    }
    Ok(snap)
}

/// InvoiceGenerated no longer sends its own email — the PaymentCaptured handler above now
/// attaches the invoice PDF to the order-received email directly, so a customer gets one
/// email per order instead of two (a plain "your invoice is ready" email arriving seconds
/// after the branded order-confirmation email, both for the same event). The outbox event is
/// still enqueued by `ensure_invoice_for_order` (unrelated bookkeeping may depend on its
/// existence), so it's consumed here rather than left to retry forever with nothing to do.
async fn deliver_invoice_generated(
    _db: &DatabaseConnection,
    event: &outbox_events::Model,
) -> Result<(), Status> {
    info!(
        event_id = event.event_id,
        "outbox: InvoiceGenerated — no separate email sent; invoice is attached to the PaymentCaptured email instead"
    );
    Ok(())
}
