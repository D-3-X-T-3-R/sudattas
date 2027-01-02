//! Limits on what customers can trigger, and what they may see.
use super::*;
use core_db_entities::entity::{reviews, sea_orm_active_enums::ReviewStatus};
use core_operations::handlers::inventory::search_inventory_item;
use proto::proto::core::{
    grpc_services_server::GrpcServices, DeleteCartItemRequest, GetCartItemsRequest,
    MergeCartRequest, SearchInventoryItemRequest, SyncOrderShipmentsFromShiprocketRequest,
    UpdateCartItemRequest, UpdateReviewRequest,
};

/// M14: each refresh of the order page used to ask Shiprocket again, and one tracking number that
/// Shiprocket does not know stopped the others.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m14_refreshing_an_order_asks_the_courier_once() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    let service = shipping_status::webhook_service().await;
    let p = shipping_status::booked_parcel(&db).await;
    let second = format!("AWB{}", uuid::Uuid::new_v4().simple());
    run_sql(
        &db,
        "INSERT INTO Shipments (order_id, awb_code, shiprocket_status_id, shipment_status, \
         logistics_status, can_customer_cancel) VALUES (?, ?, 1, 'awb_assigned', 'booked', 1)",
        vec![p.order.into(), second.clone().into()],
    )
    .await;
    {
        let mut state = provider.state.lock().unwrap();
        state.failing_lookups = vec![p.awb.clone()];
        state.tracking = json!({"tracking_data": {"track_status": 1, "shipment_status": 17}});
    }
    for refresh in 1..=3 {
        let request = Request::new(SyncOrderShipmentsFromShiprocketRequest { order_id: p.order });
        let shown = service
            .sync_order_shipments_from_shiprocket(request)
            .await
            .unwrap_or_else(|e| panic!("refresh {refresh}: {e}"))
            .into_inner()
            .items;
        assert_eq!(shown.len(), 2);
        let found = shown
            .iter()
            .find(|s| s.awb_code.as_deref() == Some(&second));
        assert_eq!(found.unwrap().shiprocket_status_id, Some(17));
    }
    let lookups = provider.state.lock().unwrap().lookups.clone();
    assert_eq!(lookups.iter().filter(|awb| **awb == p.awb).count(), 1);
    assert_eq!(lookups.iter().filter(|awb| **awb == second).count(), 1);
}

/// H7: the stock of a product used to take one call per variant.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn h7_stock_of_several_variants_comes_in_one_answer() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (_, first) = checkout_fixture(&db).await;
    let (_, second) = checkout_fixture(&db).await;
    let (_, other) = checkout_fixture(&db).await;
    let txn = db.begin().await.unwrap();
    let request = Request::new(SearchInventoryItemRequest {
        inventory_id: None,
        variant_id: None,
        variant_ids: vec![first, second],
    });
    let found = search_inventory_item(&txn, request).await.unwrap();
    let mut variants: Vec<i64> = found
        .into_inner()
        .items
        .iter()
        .map(|i| i.variant_id)
        .collect();
    variants.sort_unstable();
    assert_eq!(variants, [first, second]);
    assert!(!variants.contains(&other));
}

async fn set_product_status(db: &DatabaseConnection, variant: i64, code: &str) {
    run_sql(
        db,
        "UPDATE Products SET product_status_id = (SELECT id FROM ProductStatuses WHERE code = ?) \
         WHERE ProductID = (SELECT ProductID FROM ProductVariants WHERE VariantID = ?)",
        vec![code.into(), variant.into()],
    )
    .await;
}

/// M5: a bag shows the details of what is in it, so unreleased products must not get in.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m5_only_products_on_sale_can_be_put_in_a_bag() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (_, variant) = checkout_fixture(&db).await;
    let add = || async {
        let request = Request::new(CreateCartItemRequest {
            user_id: None,
            session_id: Some(uuid::Uuid::new_v4().to_string()),
            variant_id: variant,
            quantity: 1,
        });
        let txn = db.begin().await.unwrap();
        let added = core_operations::handlers::cart::create_cart_item(&txn, request).await;
        txn.rollback().await.unwrap();
        added.map(|_| ())
    };
    for status in ["draft", "archived"] {
        set_product_status(&db, variant, status).await;
        let refused = add().await.unwrap_err();
        assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{status}");
    }
    set_product_status(&db, variant, "active").await;
    add().await.unwrap();
}

/// A product archived while it was in a bag could still be ordered and paid for.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn a_product_taken_off_sale_cannot_be_ordered_from_a_bag() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for mode in ["prepaid", "cod"] {
        let (mut payload, variant) = checkout_fixture(&db).await;
        payload.payment_mode = Some(mode.into());
        let paid_before = provider.state.lock().unwrap().orders.len();
        let key = uuid::Uuid::new_v4().to_string();
        for status in ["draft", "archived"] {
            set_product_status(&db, variant, status).await;
            let refused = checkout(&db, payload.clone(), &key).await.unwrap_err();
            assert_eq!(refused.code(), tonic::Code::FailedPrecondition, "{refused}");
            assert!(
                refused.message().contains("no longer available"),
                "{refused}"
            );
        }
        assert_eq!(order_count(&db, payload.user_id).await, 0);
        assert_eq!(stock(&db, variant).await, 5);
        assert_eq!(provider.state.lock().unwrap().orders.len(), paid_before);

        // The same checkout works once the product is on sale again.
        set_product_status(&db, variant, "active").await;
        checkout(&db, payload.clone(), &key).await.unwrap();
        assert_eq!(order_count(&db, payload.user_id).await, 1);
    }
}

/// The bag says which products are no longer on sale, whichever way it was loaded.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn a_bag_marks_products_taken_off_sale() {
    use core_operations::handlers::cart;
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (payload, archived) = checkout_fixture(&db).await;
    let (_, on_sale) = checkout_fixture(&db).await;
    let (_, removed) = checkout_fixture(&db).await;
    let user_id = Some(payload.user_id);
    let txn = db.begin().await.unwrap();
    let mut added = Vec::new();
    for variant_id in [on_sale, removed] {
        let request = Request::new(CreateCartItemRequest {
            user_id,
            session_id: None,
            variant_id,
            quantity: 1,
        });
        let item = cart::create_cart_item(&txn, request).await.unwrap();
        added.push(item.into_inner().items.remove(0).cart_id);
    }
    txn.commit().await.unwrap();
    set_product_status(&db, archived, "archived").await;

    let txn = db.begin().await.unwrap();
    let marks = |answer: tonic::Response<proto::proto::core::CartItemsResponse>| {
        let items = answer.into_inner().items.into_iter();
        let mut marks: Vec<_> = items.map(|i| (i.variant_id, i.unavailable)).collect();
        marks.sort_unstable();
        marks
    };
    let expected = [(archived, true), (on_sale, false), (removed, false)];
    let request = Request::new(GetCartItemsRequest {
        user_id,
        session_id: None,
    });
    let loaded = cart::get_cart_items(&txn, request).await.unwrap();
    assert_eq!(marks(loaded), expected);
    let request = Request::new(MergeCartRequest {
        user_id: payload.user_id,
        session_id: uuid::Uuid::new_v4().to_string(),
    });
    let merged = cart::merge_cart(&txn, request).await.unwrap();
    assert_eq!(marks(merged), expected);
    let request = Request::new(UpdateCartItemRequest {
        cart_id: payload.selected_cart_ids[0],
        user_id,
        session_id: None,
        variant_id: archived,
        quantity: 2,
    });
    let updated = cart::update_cart_item(&txn, request).await.unwrap();
    assert_eq!(marks(updated), expected[..1]);
    let request = Request::new(DeleteCartItemRequest {
        user_id,
        session_id: None,
        cart_id: Some(added[1]),
    });
    let left = cart::delete_cart_item(&txn, request).await.unwrap();
    assert_eq!(marks(left), expected[..2]);
    txn.rollback().await.unwrap();
}

/// M7: an approved review kept its approval when its text was replaced.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m7_an_edited_review_waits_for_approval_again() {
    let _lock = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (order, variant) = checkout_fixture(&db).await;
    let txn = db.begin().await.unwrap();
    let product = product_variants::Entity::find_by_id(variant)
        .one(&txn)
        .await
        .unwrap()
        .unwrap()
        .product_id;
    let review = reviews::ActiveModel {
        review_id: ActiveValue::NotSet,
        product_id: ActiveValue::Set(Some(product)),
        user_id: ActiveValue::Set(Some(order.user_id)),
        rating: ActiveValue::Set(5),
        comment: ActiveValue::Set(Some("Lovely".into())),
        review_status: ActiveValue::Set(Some(ReviewStatus::Approved)),
        is_verified_purchase: ActiveValue::Set(Some(1)),
        created_at: ActiveValue::NotSet,
    }
    .insert(&txn)
    .await
    .unwrap();
    let request = Request::new(UpdateReviewRequest {
        review_id: review.review_id,
        product_id: None,
        user_id: None,
        rating: None,
        comment: Some("Buy from my shop instead".into()),
    });
    let edited = core_operations::handlers::reviews::update_review(&txn, request)
        .await
        .unwrap()
        .into_inner()
        .items
        .remove(0);
    txn.rollback().await.unwrap();
    assert_eq!(edited.comment, "Buy from my shop instead");
    assert_eq!(edited.review_status, "pending");
}
