use crate::cancellation_saga;
use crate::handlers::coupons::release_coupon_use;
use crate::handlers::db_errors::map_db_error_to_status;
use crate::handlers::orders::order_response;
use crate::handlers::outbox::enqueue_admin_alert;
use crate::handlers::shipments::logistics_workflow;
use crate::notifications::admin_alert::AdminAlert;
use crate::procedures::unpaid_order_cart_return;
use chrono::Utc;
use core_db_entities::entity::sea_orm_active_enums::FulfillmentStatus;
use core_db_entities::entity::{
    order_details, order_status, orders, return_request_items, return_requests,
};
use proto::proto::core::{CancelOrderItemsRequest, OrdersResponse};
use sea_orm::{
    sea_query::LockType, ColumnTrait, ConnectionTrait, DatabaseTransaction, DbBackend, EntityTrait,
    JoinType, PaginatorTrait, QueryFilter, QuerySelect, RelationTrait, Statement,
};
use std::collections::HashSet;
use tonic::{Request, Response, Status};

pub async fn cancel_order_items(
    txn: &DatabaseTransaction,
    request: Request<CancelOrderItemsRequest>,
) -> Result<Response<OrdersResponse>, Status> {
    let req = request.into_inner();
    if req.order_detail_ids.is_empty() {
        return Err(Status::invalid_argument(
            "At least one order_detail_id is required",
        ));
    }

    let order = orders::Entity::find_by_id(req.order_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order not found"))?;

    if let Some(uid) = req.acting_user_id {
        if order.user_id != uid {
            return Err(Status::not_found("Order not found"));
        }
    }

    // `acting_user_id` is only ever set for a customer's own cancellation (see delete_order.rs /
    // mutation_root.rs's delete_order and cancel_order_items resolvers, the only two callers of
    // this handler) — `None` means an admin/service call. Admin can force-cancel past the normal
    // cancel window and past "already shipped," but never past "already delivered" (use Returns
    // for that), and never past a shipment that's already progressed beyond pickup — same
    // logistics-progress cutoff a customer's own cancel button already respects.
    let is_admin_override = req.acting_user_id.is_none();

    let order_status_name = order_status::Entity::find_by_id(order.status_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .map(|row| row.status_name)
        .unwrap_or_default();
    if order_status_name.eq_ignore_ascii_case("delivered") {
        return Err(Status::failed_precondition(
            "Cancellation window closed. You can refuse delivery.",
        ));
    }

    // The order stays "not created" until its booking is saved.
    if order.fulfillment_status == FulfillmentStatus::NotCreated
        && logistics_workflow::booking_in_progress(txn, req.order_id).await?
    {
        return Err(Status::failed_precondition(
            "A courier is being booked for this order right now. Try again in a few minutes.",
        ));
    }

    if order.fulfillment_status != FulfillmentStatus::NotCreated {
        if !is_admin_override {
            return Err(Status::failed_precondition(
                "Cancellation window closed. You can refuse delivery.",
            ));
        }

        // A shipment exists — hand off to the (already-built, previously unwired) logistics
        // cancellation path instead of just cancelling locally, so the Shiprocket-side shipment
        // actually gets cancelled too, not just our own order record.
        match logistics_workflow::cancel_order_via_logistics(txn, req.order_id, req.acting_user_id)
            .await
        {
            // No active shipment needing logistics cancellation after all (already cancelled at
            // the shipment level, or none found) — fall through to the normal path below.
            Ok(_) => {}
            Err(status) if status.code() == tonic::Code::Unavailable => {
                // Shiprocket cancellation has been queued: the order was just moved to
                // `cancel_pending_logistics` and the background worker
                // (process_cancel_pending_logistics_orders) will finish the job — mark the
                // shipment and order fully cancelled, and run refund settlement — once Shiprocket
                // confirms. Don't also run the immediate item-cancellation path below: that would
                // restore inventory before the physical shipment is actually confirmed stopped,
                // and would stomp on the worker's own status transition.
                return order_as_it_is_now(txn, req.order_id).await;
            }
            // Anything else — e.g. pickup/logistics already in progress (same block a customer's
            // own cancel button would hit), or a data-integrity issue like a shipment with no
            // Shiprocket identifier to cancel — is a genuine block, not something to force past.
            Err(status) => return Err(status),
        }
    }

    if !is_admin_override {
        let cancel_window_row = txn
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"SELECT COALESCE(cancel_window_ends_at, DATE_ADD(created_at, INTERVAL ? HOUR)) AS cancel_window_ends_at
                   FROM Orders
                   WHERE OrderID = ?
                   LIMIT 1"#,
                [
                    crate::order_policy::cancel_window_hours().into(),
                    req.order_id.into(),
                ],
            ))
            .await
            .map_err(map_db_error_to_status)?
            .ok_or_else(|| Status::not_found("Order not found"))?;
        let cancel_window_ends_at: chrono::DateTime<Utc> = cancel_window_row
            .try_get("", "cancel_window_ends_at")
            .map_err(|e| Status::internal(e.to_string()))?;

        if !crate::order_policy::is_before_deadline(Utc::now(), cancel_window_ends_at) {
            return Err(Status::failed_precondition(
                "Cancellation window closed. You can refuse delivery.",
            ));
        }
    }

    let requested_ids: HashSet<i64> = req.order_detail_ids.iter().copied().collect();
    let mut items = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(req.order_id))
        .filter(order_details::Column::OrderDetailId.is_in(requested_ids.iter().copied()))
        .all(txn)
        .await
        .map_err(map_db_error_to_status)?;

    if items.len() != requested_ids.len() {
        return Err(Status::not_found(
            "One or more order_detail_ids do not belong to the order",
        ));
    }
    if items
        .iter()
        .any(|row| row.item_status.eq_ignore_ascii_case("cancelled"))
    {
        return Err(Status::failed_precondition(
            "One or more order items are already cancelled",
        ));
    }

    let open_return_count = return_request_items::Entity::find()
        .join(
            JoinType::InnerJoin,
            return_request_items::Relation::ReturnRequests.def(),
        )
        .filter(return_requests::Column::OrderId.eq(req.order_id))
        .filter(return_request_items::Column::OrderDetailId.is_in(requested_ids.iter().copied()))
        .filter(return_requests::Column::Status.is_not_in(["rejected", "cancelled"]))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)?;
    if open_return_count > 0 {
        return Err(Status::failed_precondition(
            "One or more order items already have an active return request",
        ));
    }

    let remaining_active = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(req.order_id))
        .filter(order_details::Column::ItemStatus.eq("active"))
        .filter(order_details::Column::OrderDetailId.is_not_in(requested_ids.iter().copied()))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)?;
    if remaining_active > 0 && order_status_name.eq_ignore_ascii_case("needs_review") {
        return Err(Status::failed_precondition(
            "The payment for this order is being checked, so single items cannot be cancelled yet",
        ));
    }
    // A booking that failed halfway left an order at Shiprocket, which must be cancelled there too.
    if remaining_active == 0 && order.fulfillment_status == FulfillmentStatus::NotCreated {
        match logistics_workflow::cancel_order_via_logistics(txn, req.order_id, req.acting_user_id)
            .await
        {
            Ok(_) => {}
            Err(status) if status.code() == tonic::Code::Unavailable => {
                return order_as_it_is_now(txn, req.order_id).await;
            }
            Err(status) => return Err(status),
        }
    }
    if !is_admin_override
        && remaining_active == 0
        && unpaid_order_cart_return::is_unpaid_prepaid_order(txn, &order, &order_status_name)
            .await?
    {
        unpaid_order_cart_return::return_active_items_to_cart(txn, &order).await?;
    }

    let mut changed = 0_u64;
    for row in &mut items {
        let result = txn
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::MySql,
                r#"UPDATE OrderDetails
                   SET item_status = 'cancelled',
                       cancelled_at = COALESCE(cancelled_at, UTC_TIMESTAMP())
                   WHERE OrderID = ?
                     AND OrderDetailID = ?
                     AND item_status <> 'cancelled'"#,
                [req.order_id.into(), row.order_detail_id.into()],
            ))
            .await
            .map_err(map_db_error_to_status)?;
        changed += result.rows_affected();
    }

    if changed == 0 {
        return Err(Status::failed_precondition(
            "Selected order items were already cancelled",
        ));
    }

    // Before the stock: checkout also locks the coupon first and the stock after it.
    if remaining_active == 0 {
        release_coupon_use(txn, req.order_id).await?;
    }
    cancellation_saga::restore_inventory_for_items(txn, req.order_id, &requested_ids).await?;

    let active_count = order_details::Entity::find()
        .filter(order_details::Column::OrderId.eq(req.order_id))
        .filter(order_details::Column::ItemStatus.eq("active"))
        .count(txn)
        .await
        .map_err(map_db_error_to_status)?;

    let target_status = if active_count == 0 {
        "cancelled"
    } else {
        "partially_cancelled"
    };
    let target_status_id = order_status::Entity::find()
        .filter(order_status::Column::StatusName.eq(target_status))
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::internal("Target order status is not configured"))?
        .status_id;

    txn.execute_raw(Statement::from_sql_and_values(
        DbBackend::MySql,
        r#"UPDATE Orders
           SET StatusID = ?,
               updated_at = UTC_TIMESTAMP()
           WHERE OrderID = ?"#,
        [target_status_id.into(), req.order_id.into()],
    ))
    .await
    .map_err(map_db_error_to_status)?;

    cancellation_saga::run_order_settlement(txn, req.order_id).await?;

    // Tell the admin about customer cancellations of orders they were already alerted about
    // (paid/COD-confirmed). Admin-initiated cancels and never-paid orders don't need one.
    let was_unpaid = matches!(
        order_status_name.to_ascii_lowercase().as_str(),
        "pending" | "active_sale"
    );
    if !is_admin_override && !was_unpaid {
        let alert = AdminAlert::Cancelled {
            full: active_count == 0,
            items: items
                .iter()
                .map(|row| {
                    let title = row
                        .title
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| format!("Item (variant {})", row.variant_id));
                    format!("{} x{}", title, row.quantity)
                })
                .collect(),
        };
        enqueue_admin_alert(txn, req.order_id, order.user_id, &alert).await;
    }

    order_as_it_is_now(txn, req.order_id).await
}

async fn order_as_it_is_now(
    txn: &DatabaseTransaction,
    order_id: i64,
) -> Result<Response<OrdersResponse>, Status> {
    let updated_order = orders::Entity::find_by_id(order_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Order not found"))?;

    Ok(Response::new(OrdersResponse {
        items: vec![order_response::from_model(&updated_order)],
    }))
}
