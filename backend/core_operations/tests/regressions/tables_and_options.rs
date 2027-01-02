//! Stock, sizes and colours, wishlists and roles: what may be saved, and what exists only once.
use super::checkout_and_refunds::{admin_order, place_admin};
use super::*;
use core_operations::handlers::product_variants::{create_product_variant, update_product_variant};
use proto::proto::core::{
    AddWishlistItemRequest, CreateInventoryItemRequest, CreateProductVariantRequest,
    CreateUserRoleRequest, UpdateInventoryItemRequest, UpdateProductVariantRequest,
};
use tonic::Code;

fn tag() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// A product with one variant without a size or colour, and 5 in stock. Returns both ids.
async fn product(db: &DatabaseConnection) -> (i64, i64) {
    let txn = db.begin().await.unwrap();
    let variant = seed_variant(&txn, &tag(), 1000, 5).await;
    txn.commit().await.unwrap();
    (product_of(db, variant).await, variant)
}

async fn product_of(db: &DatabaseConnection, variant: i64) -> i64 {
    count(
        db,
        "SELECT ProductID AS n FROM ProductVariants WHERE VariantID = ?",
        variant,
    )
    .await
}

async fn new_id(db: &DatabaseConnection, insert: &str) -> i64 {
    db.execute_unprepared(insert)
        .await
        .unwrap()
        .last_insert_id() as i64
}

async fn size(db: &DatabaseConnection) -> i64 {
    let name = &tag()[..12];
    new_id(
        db,
        &format!("INSERT INTO Sizes (SizeName) VALUES ('{name}')"),
    )
    .await
}

async fn colour(db: &DatabaseConnection) -> i64 {
    let name = &tag()[..12];
    new_id(
        db,
        &format!("INSERT INTO Colors (ColorName) VALUES ('{name}')"),
    )
    .await
}

async fn variant_row(db: &DatabaseConnection, id: i64) -> product_variants::Model {
    product_variants::Entity::find_by_id(id)
        .one(db)
        .await
        .unwrap()
        .unwrap()
}

// ---- M48: stock below zero swallowed the pieces that came back later. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m48_stock_cannot_be_saved_below_zero() {
    let db = isolated_db().await;
    let (_, variant) = product(&db).await;
    let row = inventory::Entity::find()
        .filter(inventory::Column::VariantId.eq(variant))
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    for (quantity, reorder) in [(Some(-5), None), (None, Some(-1))] {
        let txn = db.begin().await.unwrap();
        let error = core_operations::handlers::inventory::update_inventory_item(
            &txn,
            Request::new(UpdateInventoryItemRequest {
                inventory_id: row.inventory_id,
                variant_id: None,
                quantity_available: quantity,
                reorder_level: reorder,
                expected_quantity_available: None,
            }),
        )
        .await
        .expect_err("a negative number was saved");
        assert_eq!(error.code(), Code::InvalidArgument, "{error}");

        let error = core_operations::handlers::inventory::create_inventory_item(
            &txn,
            Request::new(CreateInventoryItemRequest {
                variant_id: variant,
                quantity_available: quantity.unwrap_or(0),
                reorder_level: reorder.unwrap_or(0),
            }),
        )
        .await
        .expect_err("a negative number was saved");
        assert_eq!(error.code(), Code::InvalidArgument, "{error}");
        txn.rollback().await.unwrap();
    }
    assert_eq!(stock(&db, variant).await, 5);
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m48_the_database_refuses_stock_below_zero() {
    let db = isolated_db().await;
    let (_, variant) = product(&db).await;
    let error = db
        .execute_unprepared(&format!(
            "UPDATE Inventory SET QuantityAvailable = QuantityAvailable - 6 WHERE VariantID = {variant}"
        ))
        .await
        .expect_err("stock went below zero");
    assert!(
        error.to_string().contains("chk_inventory_not_negative"),
        "{error}"
    );
    assert_eq!(stock(&db, variant).await, 5);
}

// ---- M45: a large extra price became ₹0, and a negative one made the product cheaper. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m45_an_extra_price_must_fit_and_not_be_negative() {
    let db = isolated_db().await;
    let (product, variant) = product(&db).await;
    let size = size(&db).await;
    for (price, allowed) in [
        (4_294_967_296, false),
        (-50_000, false),
        (0, true),
        (i64::from(i32::MAX), true),
    ] {
        let txn = db.begin().await.unwrap();
        let created = create_product_variant(
            &txn,
            Request::new(CreateProductVariantRequest {
                product_id: product,
                size_id: Some(size),
                color_id: None,
                additional_price_paise: Some(price),
            }),
        )
        .await;
        let updated = update_product_variant(
            &txn,
            Request::new(UpdateProductVariantRequest {
                variant_id: variant,
                additional_price_paise: Some(price),
                ..Default::default()
            }),
        )
        .await;
        txn.rollback().await.unwrap();
        for result in [created, updated] {
            match result {
                Ok(saved) => {
                    assert!(allowed, "{price} was saved");
                    let saved = saved.into_inner().items[0].additional_price_paise;
                    assert_eq!(saved, Some(price));
                }
                Err(error) => {
                    assert!(!allowed, "{price}: {error}");
                    assert_eq!(error.code(), Code::InvalidArgument, "{error}");
                }
            }
        }
    }
}

// ---- M46: changing "M" to no size was accepted, and the size stayed "M". ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m46_a_size_or_colour_can_be_removed() {
    let db = isolated_db().await;
    let (_, variant) = product(&db).await;
    let (size, colour) = (size(&db).await, colour(&db).await);
    let save = |clear_size, clear_color| {
        let db = db.clone();
        async move {
            let txn = db.begin().await.unwrap();
            update_product_variant(
                &txn,
                Request::new(UpdateProductVariantRequest {
                    variant_id: variant,
                    clear_size,
                    clear_color,
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
            txn.commit().await.unwrap();
            let row = variant_row(&db, variant).await;
            (row.size_id, row.color_id)
        }
    };
    run_sql(
        &db,
        "UPDATE ProductVariants SET SizeID = ?, ColorID = ? WHERE VariantID = ?",
        vec![size.into(), colour.into(), variant.into()],
    )
    .await;
    assert_eq!(
        save(None, None).await,
        (Some(size), Some(colour)),
        "not sent"
    );
    assert_eq!(save(Some(true), None).await, (None, Some(colour)));
    assert_eq!(save(None, Some(true)).await, (None, None));
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m46_a_size_cannot_be_both_set_and_removed() {
    let db = isolated_db().await;
    let (_, variant) = product(&db).await;
    let size = size(&db).await;
    let txn = db.begin().await.unwrap();
    let error = update_product_variant(
        &txn,
        Request::new(UpdateProductVariantRequest {
            variant_id: variant,
            size_id: Some(size),
            clear_size: Some(true),
            ..Default::default()
        }),
    )
    .await
    .expect_err("the two contradict each other");
    assert_eq!(error.code(), Code::InvalidArgument, "{error}");
}

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m46_a_sold_variant_stays_with_its_product() {
    let db = isolated_db().await;
    let (request, sold) = checkout_fixture(&db).await;
    let (other, unsold) = product(&db).await;
    let own = product_of(&db, sold).await;
    place_admin(&db, admin_order(&request, &[(sold, 1, 1000)]), None)
        .await
        .unwrap();

    let size = size(&db).await;
    let txn = db.begin().await.unwrap();
    let move_to = |variant_id, product_id| UpdateProductVariantRequest {
        variant_id,
        product_id: Some(product_id),
        size_id: Some(size),
        ..Default::default()
    };
    let error = update_product_variant(&txn, Request::new(move_to(sold, other)))
        .await
        .expect_err("an old order would show another product");
    assert_eq!(error.code(), Code::FailedPrecondition, "{error}");

    // The admin form always sends the product, so its own one must be accepted.
    update_product_variant(&txn, Request::new(move_to(sold, own)))
        .await
        .unwrap();
    update_product_variant(&txn, Request::new(move_to(unsold, own)))
        .await
        .expect_err("the size is taken there");
    txn.rollback().await.unwrap();
}

// ---- M47: two saves at once made two "Free size" rows with their own stock. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m47_two_saves_at_once_make_one_free_size() {
    let db = isolated_db().await;
    let (product, first) = product(&db).await;
    let size = size(&db).await;
    run_sql(
        &db,
        "UPDATE ProductVariants SET SizeID = ? WHERE VariantID = ?",
        vec![size.into(), first.into()],
    )
    .await;
    let create = || CreateProductVariantRequest {
        product_id: product,
        size_id: None,
        color_id: None,
        additional_price_paise: None,
    };
    let clear = || UpdateProductVariantRequest {
        variant_id: first,
        clear_size: Some(true),
        ..Default::default()
    };

    // The first save is not finished when the other two start.
    let txn = db.begin().await.unwrap();
    create_product_variant(&txn, Request::new(create()))
        .await
        .unwrap();
    let second = tokio::spawn({
        let (db, request) = (db.clone(), create());
        async move {
            let txn = db.begin().await.unwrap();
            let result = create_product_variant(&txn, Request::new(request)).await;
            txn.commit().await.unwrap();
            result.map(|_| ())
        }
    });
    let third = tokio::spawn({
        let (db, request) = (db.clone(), clear());
        async move {
            let txn = db.begin().await.unwrap();
            let result = update_product_variant(&txn, Request::new(request)).await;
            txn.commit().await.unwrap();
            result.map(|_| ())
        }
    });
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    txn.commit().await.unwrap();

    for other in [second.await.unwrap(), third.await.unwrap()] {
        let error = other.expect_err("a second free size was saved");
        assert_eq!(error.code(), Code::AlreadyExists, "{error}");
    }
    let free = count(
        &db,
        "SELECT COUNT(*) AS n FROM ProductVariants \
         WHERE ProductID = ? AND SizeID IS NULL AND ColorID IS NULL",
        product,
    )
    .await;
    assert_eq!(free, 1);
}

// ---- M55: a double click saved a product to the wishlist twice. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m55_a_product_is_in_a_wishlist_once() {
    let db = isolated_db().await;
    let (request, variant) = checkout_fixture(&db).await;
    let product = product_of(&db, variant).await;
    let add = || {
        let db = db.clone();
        async move {
            let txn = db.begin().await.unwrap();
            let saved = core_operations::handlers::wishlist::add_wishlist_item(
                &txn,
                Request::new(AddWishlistItemRequest {
                    user_id: request.user_id,
                    product_id: product,
                }),
            )
            .await
            .unwrap()
            .into_inner()
            .items
            .remove(0);
            txn.commit().await.unwrap();
            saved.wishlist_id
        }
    };
    let (one, other) = tokio::join!(add(), add());
    assert_eq!(one, other, "both clicks get the same entry");
    assert_eq!(add().await, one, "and so does a later one");
    let saved = count(
        &db,
        "SELECT COUNT(*) AS n FROM Wishlist WHERE UserID = ?",
        request.user_id,
    )
    .await;
    assert_eq!(saved, 1);
}

// ---- M58: each role existed twice, so removing one left the other working. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m58_each_role_exists_once() {
    let db = isolated_db().await;
    let copies = count(
        &db,
        "SELECT COUNT(*) - COUNT(DISTINCT RoleName) AS n FROM UserRoles WHERE RoleID > ?",
        0,
    )
    .await;
    assert_eq!(copies, 0);

    let role_name = format!("role_{}", tag());
    let txn = db.begin().await.unwrap();
    let create = || {
        core_operations::handlers::user_roles::create_user_role(
            &txn,
            Request::new(CreateUserRoleRequest {
                role_name: role_name.clone(),
            }),
        )
    };
    create().await.unwrap();
    let error = create().await.expect_err("the role exists");
    assert_eq!(error.code(), Code::AlreadyExists, "{error}");
    assert!(error.message().contains("role"), "{error}");
    txn.rollback().await.unwrap();
}

// ---- M68: these lookups read a whole table, and the refund worker locked rows it passed over. ----

#[tokio::test]
#[ignore = "isolated MySQL"]
async fn m68_growing_tables_are_searched_through_an_index() {
    let db = isolated_db().await;
    for (table, columns) in [
        ("Shipments", "shiprocket_order_id"),
        ("RefundAttempts", "gateway_refund_id"),
        ("RefundAttempts", "status,updated_at"),
        ("RefundEvidenceV2", "order_id,payment_id"),
        ("Orders", "refund_settlement_status"),
    ] {
        let row = db
            .query_one_raw(Statement::from_sql_and_values(
                sea_orm::DbBackend::MySql,
                "SELECT COUNT(*) AS n FROM (SELECT GROUP_CONCAT(COLUMN_NAME ORDER BY SEQ_IN_INDEX) AS cols \
                 FROM information_schema.STATISTICS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ? \
                 GROUP BY INDEX_NAME) i WHERE CONCAT(cols, ',') LIKE CONCAT(?, ',%')",
                [table.into(), columns.into()],
            ))
            .await
            .unwrap()
            .unwrap();
        let found: i64 = row.try_get("", "n").unwrap();
        assert!(found > 0, "{table} has no index on {columns}");
    }
}
