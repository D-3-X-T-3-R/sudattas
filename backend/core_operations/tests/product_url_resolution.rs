use core_db_entities::entity::products;
use core_operations::handlers::products::search_product;
use proto::proto::core::SearchProductRequest;
use sea_orm::{DatabaseBackend, MockDatabase, TransactionTrait};
use tonic::Request;

#[tokio::test]
async fn url_keys_use_exact_slug_filters() {
    let db = MockDatabase::new(DatabaseBackend::MySql)
        .append_query_results(vec![Vec::<products::Model>::new()])
        .into_connection();
    let txn = db.begin().await.unwrap();
    let response = search_product(
        &txn,
        Request::new(SearchProductRequest {
            url_key: Some("folk-fusion".into()),
            limit: Some(2),
            ..Default::default()
        }),
    )
    .await
    .unwrap();
    assert!(response.into_inner().items.is_empty());
    txn.rollback().await.unwrap();
    let log = format!("{:?}", db.into_transaction_log());
    assert!(log.contains("`slug` = ?"), "{log}");
    assert!(!log.contains("SUBSTRING_INDEX"), "{log}");
    assert!(!log.contains("LIKE"), "{log}");
}

#[tokio::test]
async fn malformed_url_key_is_rejected_before_querying() {
    let db = MockDatabase::new(DatabaseBackend::MySql).into_connection();
    let txn = db.begin().await.unwrap();
    let error = search_product(
        &txn,
        Request::new(SearchProductRequest {
            url_key: Some("bad/value".into()),
            ..Default::default()
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), tonic::Code::InvalidArgument);
}
