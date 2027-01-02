//! R32: the shop can limit how many pieces of a product a customer may buy in one order. All sizes
//! and colours of the product count together.
use super::checkout_and_refunds::{admin_order, place_admin};
use super::*;
use core_operations::handlers::cart::{create_cart_item, update_cart_item};
use core_operations::handlers::products::{create_product, get_products_by_id, update_product};
use proto::proto::core::{
    CartItemResponse, CreateProductRequest, GetProductsByIdRequest, UpdateCartItemRequest,
    UpdateProductRequest,
};
use tonic::{Code, Status};

/// Another size or colour of the same product, with 5 in stock.
async fn sibling(db: &DatabaseConnection, variant: i64) -> i64 {
    let id = db
        .execute_unprepared(&format!(
            "INSERT INTO ProductVariants (ProductID, AdditionalPrice) \
             SELECT ProductID, 0 FROM ProductVariants WHERE VariantID = {variant}"
        ))
        .await
        .unwrap()
        .last_insert_id() as i64;
    run_sql(
        db,
        "INSERT INTO Inventory (VariantID, QuantityAvailable) VALUES (?, 5)",
        vec![id.into()],
    )
    .await;
    id
}

async fn set_limit(db: &DatabaseConnection, variant: i64, limit: Option<i64>) {
    run_sql(
        db,
        "UPDATE Products SET max_per_order = ? \
         WHERE ProductID = (SELECT ProductID FROM ProductVariants WHERE VariantID = ?)",
        vec![limit.into(), variant.into()],
    )
    .await;
}

/// The signed-in customer or the visitor that a bag belongs to.
#[derive(Clone)]
struct Owner(Option<i64>, Option<String>);

async fn add(
    db: &DatabaseConnection,
    owner: &Owner,
    variant_id: i64,
    quantity: i64,
) -> Result<CartItemResponse, Status> {
    let txn = db.begin().await.unwrap();
    let request = Request::new(CreateCartItemRequest {
        user_id: owner.0,
        session_id: owner.1.clone(),
        variant_id,
        quantity,
    });
    let line = create_cart_item(&txn, request).await?;
    txn.commit().await.unwrap();
    Ok(line.into_inner().items.remove(0))
}

async fn change(
    db: &DatabaseConnection,
    owner: &Owner,
    cart_id: i64,
    variant_id: i64,
    quantity: i64,
) -> Result<CartItemResponse, Status> {
    let txn = db.begin().await.unwrap();
    let request = Request::new(UpdateCartItemRequest {
        cart_id,
        user_id: owner.0,
        session_id: owner.1.clone(),
        variant_id,
        quantity,
    });
    let line = update_cart_item(&txn, request).await?;
    txn.commit().await.unwrap();
    Ok(line.into_inner().items.remove(0))
}

#[track_caller]
fn assert_over_limit<T: std::fmt::Debug>(result: Result<T, Status>, limit: i64) {
    let refused = result.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused}");
    let expected = format!(" is limited to {limit} per order");
    assert!(refused.message().contains(&expected), "{refused}");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_a_bag_takes_no_more_than_the_limit() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (payload, red) = checkout_fixture(&db).await;
    let blue = sibling(&db, red).await;
    set_limit(&db, red, Some(2)).await;
    let customer = Owner(Some(payload.user_id), None);
    let visitor = Owner(None, Some(uuid::Uuid::new_v4().to_string()));
    add(&db, &visitor, red, 1).await.unwrap(); // The customer's bag has one already.

    for owner in [&customer, &visitor] {
        assert_over_limit(add(&db, owner, blue, 2).await, 2);
        let line = add(&db, owner, blue, 1).await.unwrap();
        assert_over_limit(add(&db, owner, blue, 1).await, 2);
        assert_over_limit(add(&db, owner, red, 1).await, 2);
        assert_over_limit(change(&db, owner, line.cart_id, blue, 2).await, 2);
        assert_eq!(
            change(&db, owner, line.cart_id, blue, 1)
                .await
                .unwrap()
                .quantity,
            1
        );
    }

    // Other products are not affected.
    let (_, other) = checkout_fixture(&db).await;
    add(&db, &customer, other, 5).await.unwrap();
}

/// The shop can set a limit while more is already in someone's bag.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_a_bag_above_a_new_limit_can_be_reduced() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (payload, red) = checkout_fixture(&db).await;
    let blue = sibling(&db, red).await;
    let customer = Owner(Some(payload.user_id), None);
    let line = add(&db, &customer, blue, 4).await.unwrap().cart_id;
    set_limit(&db, red, Some(2)).await;

    assert_over_limit(change(&db, &customer, line, blue, 5).await, 2);
    for quantity in [3, 2, 1] {
        change(&db, &customer, line, blue, quantity).await.unwrap();
    }
    assert_over_limit(change(&db, &customer, line, blue, 2).await, 2);
}

/// Checkout has the last word: a bag can be above the limit if it was filled before the limit was
/// set, or joined with the bag from before signing in.
#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_checkout_refuses_an_order_above_the_limit() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let provider = Provider::start().await;
    for mode in ["prepaid", "cod"] {
        let (mut payload, red) = checkout_fixture(&db).await;
        let blue = sibling(&db, red).await;
        let customer = Owner(Some(payload.user_id), None);
        payload.payment_mode = Some(mode.into());
        let second = add(&db, &customer, blue, 1).await.unwrap().cart_id;
        payload.selected_cart_ids.push(second);
        set_limit(&db, red, Some(1)).await;

        let paid_before = provider.state.lock().unwrap().orders.len();
        let key = uuid::Uuid::new_v4().to_string();
        assert_over_limit(checkout(&db, payload.clone(), &key).await, 1);
        assert_eq!(order_count(&db, payload.user_id).await, 0);
        assert_eq!((stock(&db, red).await, stock(&db, blue).await), (5, 5));
        assert_eq!(provider.state.lock().unwrap().orders.len(), paid_before);

        // What fits in the limit can be ordered, and the limit is per order, not per customer.
        set_limit(&db, red, Some(2)).await;
        checkout(&db, payload.clone(), &key).await.unwrap();
        let again = add(&db, &customer, red, 2).await.unwrap().cart_id;
        payload.selected_cart_ids = vec![again];
        let key = uuid::Uuid::new_v4().to_string();
        checkout(&db, payload.clone(), &key).await.unwrap();
        assert_eq!(order_count(&db, payload.user_id).await, 2);
    }
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_an_admin_goes_over_the_limit_only_after_confirming() {
    let _guard = ENV_LOCK.lock().await;
    let db = isolated_db().await;
    let (fixture, red) = checkout_fixture(&db).await;
    let blue = sibling(&db, red).await;
    set_limit(&db, red, Some(2)).await;
    let mut order = admin_order(&fixture, &[(red, 2, 2000), (blue, 1, 1000)]);
    let key = uuid::Uuid::new_v4().to_string();

    assert_over_limit(place_admin(&db, order.clone(), Some(&key)).await, 2);
    assert_eq!(order_count(&db, fixture.user_id).await, 0);
    assert_eq!((stock(&db, red).await, stock(&db, blue).await), (5, 5));

    // The same form, sent again after the warning.
    order.allow_over_limit = true;
    place_admin(&db, order, Some(&key)).await.unwrap();
    assert_eq!(order_count(&db, fixture.user_id).await, 1);
    assert_eq!((stock(&db, red).await, stock(&db, blue).await), (3, 4));

    // An order within the limit needs no confirmation.
    let order = admin_order(&fixture, &[(red, 1, 1000), (blue, 1, 1000)]);
    place_admin(&db, order, None).await.unwrap();
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn r32_the_limit_is_saved_kept_and_removed_with_the_product() {
    let _guard = ENV_LOCK.lock().await;
    let db = &isolated_db().await;
    let (_, variant) = checkout_fixture(db).await;
    let category_id = count(
        db,
        "SELECT p.CategoryID AS n FROM Products p \
         JOIN ProductVariants v ON v.ProductID = p.ProductID WHERE v.VariantID = ?",
        variant,
    )
    .await;
    let new = |limit| CreateProductRequest {
        name: "Limited saree".into(),
        price_paise: 1000,
        cost_price_paise: Some(500),
        category_id,
        product_code: Some(uuid::Uuid::new_v4().simple().to_string()),
        max_per_order: limit,
        ..Default::default()
    };
    let create = |limit| async move {
        let txn = db.begin().await.unwrap();
        let made = create_product(&txn, Request::new(new(limit))).await?;
        txn.commit().await.unwrap();
        Ok::<_, Status>(made.into_inner().items.remove(0))
    };
    let made = create(Some(1)).await.unwrap();
    assert_eq!(made.max_per_order, Some(1));
    for none in [None, Some(0)] {
        assert_eq!(create(none).await.unwrap().max_per_order, None);
    }

    let save = |limit| async move {
        let txn = db.begin().await.unwrap();
        let request = UpdateProductRequest {
            product_id: made.product_id,
            name: "Limited saree".into(),
            price_paise: 1000,
            cost_price_paise: Some(500),
            category_id,
            max_per_order: limit,
            ..Default::default()
        };
        update_product(&txn, Request::new(request)).await?;
        let request = GetProductsByIdRequest {
            product_ids: vec![made.product_id],
        };
        let read = get_products_by_id(&txn, Request::new(request)).await?;
        txn.commit().await.unwrap();
        Ok::<_, Status>(read.into_inner().items[0].max_per_order)
    };
    assert_eq!(save(Some(3)).await.unwrap(), Some(3));
    assert_eq!(save(None).await.unwrap(), Some(3), "not sent, not changed");
    for wrong in [-1, 1000, i64::MAX] {
        assert_eq!(
            save(Some(wrong)).await.unwrap_err().code(),
            Code::InvalidArgument
        );
        assert_eq!(
            create(Some(wrong)).await.unwrap_err().code(),
            Code::InvalidArgument
        );
    }
    assert_eq!(save(Some(0)).await.unwrap(), None, "0 takes the limit away");
}
