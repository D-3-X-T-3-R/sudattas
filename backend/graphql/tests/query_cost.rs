//! H7: one small query must not cause a flood of calls to core.

#![allow(clippy::result_large_err)]

mod core_stand_in;

use core_stand_in::{ask, guest, reply, Core};
use graphql::schema;
use prost::Message;
use proto::proto::core::{
    InventoryItemResponse, InventoryItemsResponse, ProductImagesResponse, ProductResponse,
    ProductVariantResponse, ProductVariantsResponse, ProductsResponse, SearchProductRequest,
    SizesResponse,
};
use proto::tonic::Status;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const VARIANTS: i64 = 6;

/// A catalogue of `products` products with six variants each, three of every variant in stock.
fn catalogue(products: i64) -> impl Fn(&str, &[u8]) -> Result<Vec<u8>, Status> {
    move |method, _| match method {
        "SearchProduct" => reply(ProductsResponse {
            items: (1..=products)
                .map(|product_id| ProductResponse {
                    product_id,
                    ..Default::default()
                })
                .collect(),
        }),
        "SearchProductVariant" => reply(ProductVariantsResponse {
            items: (1..=VARIANTS)
                .map(|variant_id| ProductVariantResponse {
                    variant_id,
                    size_id: Some(variant_id),
                    ..Default::default()
                })
                .collect(),
        }),
        "SearchProductImage" => reply(ProductImagesResponse::default()),
        "SearchSize" => reply(SizesResponse::default()),
        "SearchInventoryItem" => reply(InventoryItemsResponse {
            items: (1..=VARIANTS)
                .map(|variant_id| InventoryItemResponse {
                    variant_id,
                    quantity_available: 3,
                    ..Default::default()
                })
                .collect(),
        }),
        _ => Err(Status::unimplemented(method.to_string())),
    }
}

/// Following links between objects must always come to an end. A loop such as product -> images
/// -> product multiplies the calls with every level.
#[tokio::test]
async fn h7_objects_do_not_link_back_to_each_other() {
    let query = "{ __schema { types { name kind fields { type { name kind ofType { name kind \
                 ofType { name kind ofType { name kind } } } } } } } }";
    let (types, errors) =
        juniper::execute(query, None, &schema(), &juniper::Variables::new(), &guest())
            .await
            .unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    let types = serde_json::to_value(types).unwrap();
    let mut links: HashMap<String, Vec<String>> = HashMap::new();
    for object in types["__schema"]["types"].as_array().unwrap() {
        let name = object["name"].as_str().unwrap();
        if object["kind"] != "OBJECT" || name.starts_with("__") {
            continue;
        }
        for field in object["fields"].as_array().unwrap() {
            let mut target = &field["type"];
            while !target["ofType"].is_null() {
                target = &target["ofType"];
            }
            if target["kind"] == "OBJECT" {
                let target = target["name"].as_str().unwrap().to_string();
                links.entry(name.to_string()).or_default().push(target);
            }
        }
    }
    fn follow(path: &mut Vec<String>, links: &HashMap<String, Vec<String>>) {
        for next in links.get(path.last().unwrap()).into_iter().flatten() {
            assert!(!path.contains(next), "loop: {path:?} -> {next}");
            path.push(next.clone());
            follow(path, links);
            path.pop();
        }
    }
    for start in links.keys() {
        follow(&mut vec![start.clone()], &links);
    }
}

#[tokio::test]
async fn h7_a_list_without_a_limit_gets_one_page() {
    let core = Core::start(catalogue(1)).await;
    ask(guest(), "{ searchProduct(search: {}) { name } }").await;
    let asked = SearchProductRequest::decode(&*core.calls("SearchProduct")[0]).unwrap();
    assert_eq!(asked.limit, Some(50));
}

#[tokio::test]
async fn h7_stock_takes_one_call_however_many_variants_there_are() {
    let core = Core::start(catalogue(1)).await;
    let query = r#"{ searchProduct(search: { limit: "1" }) { variantStock { quantity } } }"#;
    let shown = ask(guest(), query).await;
    let stock = &shown["data"]["searchProduct"][0]["variantStock"];
    assert_eq!(stock.as_array().unwrap().len(), VARIANTS as usize);
    assert!(stock.as_array().unwrap().iter().all(|v| v["quantity"] == 3));
    assert_eq!(core.calls("SearchInventoryItem").len(), 1);

    let core = {
        drop(core);
        Core::start(catalogue(1)).await
    };
    let query = r#"{ searchProduct(search: { limit: "1" }) { stockQuantity } }"#;
    let shown = ask(guest(), query).await;
    assert_eq!(shown["data"]["searchProduct"][0]["stockQuantity"], "18");
    assert_eq!(core.calls("SearchInventoryItem").len(), 1);
}

/// What the shop's product pages ask for.
const PRODUCT_LIST: &str = r#"searchProduct(search: { limit: "50" }) {
    productId slug name stockQuantity images { thumbnailUrl url } variantStock { quantity }
}"#;

#[tokio::test]
async fn h7_the_shops_product_list_is_allowed() {
    let _core = Core::start(catalogue(0)).await;
    let shown = ask(guest(), &format!("{{ {PRODUCT_LIST} }}")).await;
    assert!(shown["errors"].is_null(), "{shown}");
}

#[tokio::test]
async fn h7_many_full_lists_in_one_query_are_refused() {
    let core = Core::start(catalogue(50)).await;
    let lists: String = (0..4).map(|n| format!("a{n}: {PRODUCT_LIST} ")).collect();
    let refused = ask(guest(), &format!("{{ {lists} }}")).await;
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("too many"), "{message}");
    assert_eq!(core.total_calls(), 0);
}

#[tokio::test]
async fn h7_a_query_does_not_wait_forever() {
    std::env::set_var("GRAPHQL_QUERY_TIMEOUT_SEC", "1");
    let _core = Core::start(|_, _| {
        std::thread::sleep(Duration::from_secs(4));
        Err(Status::unavailable("late"))
    })
    .await;
    let started = Instant::now();
    let answer = ask(guest(), "{ searchCategory(search: {}) { name } }").await;
    std::env::remove_var("GRAPHQL_QUERY_TIMEOUT_SEC");
    assert!(started.elapsed() < Duration::from_secs(3), "{answer}");
    assert!(answer["errors"][0]["message"]
        .as_str()
        .unwrap()
        .contains("too long"));
}
