//! What guests and customers get to see, with a stand-in for core.

#![allow(clippy::result_large_err)]

mod core_stand_in;

use core_stand_in::{admin, ask, customer, guest, reply, Core};
use prost::Message;
use proto::proto::core::{
    CartItemResponse, CartItemsResponse, OrderEventResponse, OrderEventsResponse, OrderResponse,
    OrdersResponse, ProductImagesResponse, ProductsResponse, ReviewResponse, ReviewsResponse,
    SearchProductRequest, SearchReviewRequest, UsersResponse, WishlistItemResponse,
    WishlistItemsResponse,
};
use proto::tonic::Status;
use serde_json::json;

#[tokio::test]
async fn m14_customers_do_not_see_what_was_noted_about_their_order() {
    let _core = Core::start(|method, _| match method {
        "SearchOrder" => reply(OrdersResponse {
            items: vec![OrderResponse {
                order_id: 5,
                ..Default::default()
            }],
        }),
        "GetOrderEvents" => reply(OrderEventsResponse {
            items: vec![OrderEventResponse {
                event_id: 1,
                order_id: 5,
                event_type: "shipment_booking_failed".into(),
                actor_type: "system".into(),
                message: "HTTP 400: wallet balance is too low".into(),
                ..Default::default()
            }],
        }),
        _ => Err(Status::unimplemented(method.to_string())),
    })
    .await;
    let query = r#"{ getOrderEvents(orderId: "5") { eventType message } }"#;

    let seen = ask(customer("7"), query).await;
    assert_eq!(
        seen["data"]["getOrderEvents"],
        json!([{ "eventType": "shipment_booking_failed", "message": "" }])
    );
    let seen = ask(admin(), query).await;
    assert_eq!(
        seen["data"]["getOrderEvents"][0]["message"],
        "HTTP 400: wallet balance is too low"
    );
}

/// M5: image search listed the pictures of products that are not on sale yet.
#[tokio::test]
async fn m5_only_admins_can_search_all_images() {
    let core = Core::start(|_, _| reply(ProductImagesResponse::default())).await;
    let query = "{ searchProductImage(search: {}) { productId url } }";
    for visitor in [guest(), customer("7")] {
        let refused = ask(visitor, query).await;
        assert!(refused["errors"][0]["message"].is_string(), "{refused}");
    }
    assert_eq!(core.total_calls(), 0);
    let shown = ask(admin(), query).await;
    assert!(shown["errors"].is_null(), "{shown}");
}

/// M5: a wishlist accepts any product id, and then showed that product's details.
#[tokio::test]
async fn m5_wishlists_show_customers_only_products_on_sale() {
    let core = Core::start(|method, _| match method {
        "SearchWishlistItem" => reply(WishlistItemsResponse {
            items: vec![WishlistItemResponse {
                wishlist_id: 1,
                user_id: 7,
                product_id: 3,
                ..Default::default()
            }],
        }),
        "SearchProduct" => reply(ProductsResponse::default()),
        _ => Err(Status::unimplemented(method.to_string())),
    })
    .await;
    let query = r#"{ searchWishlistItem(search: { userId: "7" }) { productDetails { name } } }"#;
    for visitor in [customer("7"), admin()] {
        let shown = ask(visitor, query).await;
        assert!(shown["errors"].is_null(), "{shown}");
    }
    let asked: Vec<_> = core
        .calls("SearchProduct")
        .iter()
        .map(|request| SearchProductRequest::decode(&**request).unwrap())
        .map(|request| request.product_status_code)
        .collect();
    assert_eq!(asked, [Some("active".to_string()), None]);
}

/// The bag page shows which items can no longer be ordered.
#[tokio::test]
async fn a_bag_says_which_items_are_unavailable() {
    let _core = Core::start(|_, _| {
        let item = |cart_id, unavailable| CartItemResponse {
            cart_id,
            unavailable,
            ..Default::default()
        };
        reply(CartItemsResponse {
            items: vec![item(1, true), item(2, false)],
        })
    })
    .await;
    let query = r#"{ getCartItems(userId: "7") { cartId unavailable } }"#;
    let shown = ask(customer("7"), query).await;
    assert_eq!(
        shown["data"]["getCartItems"],
        json!([{ "cartId": "1", "unavailable": true }, { "cartId": "2", "unavailable": false }]),
        "{shown}"
    );
}

/// M6: anyone could read comments that were not approved, and who wrote them.
#[tokio::test]
async fn m6_visitors_see_approved_reviews_without_their_authors() {
    let core = Core::start(|_, _| {
        reply(ReviewsResponse {
            items: vec![ReviewResponse {
                review_id: 1,
                user_id: 42,
                comment: "Lovely".into(),
                ..Default::default()
            }],
        })
    })
    .await;
    let asked = |core: &Core| {
        let calls = core.calls("SearchReview");
        SearchReviewRequest::decode(&**calls.last().unwrap()).unwrap()
    };
    let query = r#"{ searchReview(input: { productId: "3", statusFilter: "rejected" }) {
        userId comment } }"#;
    for visitor in [guest(), customer("7")] {
        let shown = ask(visitor, query).await;
        let review = &shown["data"]["searchReview"][0];
        assert_eq!(review["comment"], "Lovely", "{shown}");
        assert_eq!(review["userId"], "");
        assert_eq!(asked(&core).status_filter.as_deref(), Some("approved"));
    }
    let shown = ask(admin(), query).await;
    assert_eq!(shown["data"]["searchReview"][0]["userId"], "42");
    assert_eq!(asked(&core).status_filter.as_deref(), Some("rejected"));
}

/// M6: customers still find their own reviews, whatever their status, but not someone else's.
#[tokio::test]
async fn m6_customers_can_list_only_their_own_reviews_by_author() {
    let core = Core::start(|_, _| reply(ReviewsResponse::default())).await;
    let query = r#"{ searchReview(input: { userId: "42" }) { comment } }"#;
    for visitor in [guest(), customer("7")] {
        let refused = ask(visitor, query).await;
        assert!(refused["errors"][0]["message"].is_string(), "{refused}");
    }
    assert_eq!(core.total_calls(), 0);
    let shown = ask(customer("42"), query).await;
    assert!(shown["errors"].is_null(), "{shown}");
    let asked = SearchReviewRequest::decode(&*core.calls("SearchReview")[0]).unwrap();
    assert_eq!((asked.user_id, asked.status_filter), (Some(42), None));
}

/// M54: customers cannot delete their own account. This is by design.
#[tokio::test]
async fn m54_only_admins_can_delete_an_account() {
    let core = Core::start(|_, _| reply(UsersResponse::default())).await;
    let query = r#"mutation { deleteUser(input: { userId: "7" }) { userId } }"#;
    let refused = ask(customer("7"), query).await;
    assert!(refused["errors"][0]["message"].is_string(), "{refused}");
    assert_eq!(core.total_calls(), 0);
    let deleted = ask(admin(), query).await;
    assert!(deleted["errors"].is_null(), "{deleted}");
    assert_eq!(core.calls("DeleteUser").len(), 1);
}
