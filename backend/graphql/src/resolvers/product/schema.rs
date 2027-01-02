use juniper::{graphql_object, FieldResult, GraphQLInputObject};

use crate::resolvers::{
    category::schema::{Category, SearchCategory},
    product_images::schema::{ProductImage, SearchProductImage},
};

/// Per-size stock for storefront size selector. Empty or only variants with no size = "free size".
#[derive(Default, Debug, Clone)]
pub struct ProductVariantStock {
    pub variant_id: String,
    pub color_id: Option<String>,
    pub color_name: Option<String>,
    pub additional_price_paise: String,
    pub size_id: String,
    pub size_name: String,
    pub quantity: i32,
    pub reorder_level: i32,
}

#[derive(Default, Debug, Clone)]
pub struct Product {
    pub product_id: String,
    pub name: String,
    pub description: Option<String>,
    /// Price in minor units (paise); use formatted for display.
    pub amount_paise: i64,
    pub formatted: String,
    pub stock_quantity: Option<String>,
    pub category_id: Option<String>,
    pub sku: Option<String>,
    pub slug: Option<String>,
    pub fabric: Option<String>,
    pub weave: Option<String>,
    pub occasion: Option<String>,
    pub has_blouse_piece: Option<bool>,
    pub care_instructions: Option<String>,
    pub product_status_id: Option<String>,
    /// SEO <title>; storefront falls back to a name-based default when unset.
    pub meta_title: Option<String>,
    /// SEO meta description; storefront falls back to a description-based default when unset.
    pub meta_description: Option<String>,
    pub max_per_order: Option<i32>,
}

#[graphql_object]
#[graphql(description = "Product Data")]
impl Product {
    async fn product_id(&self) -> &String {
        &self.product_id
    }

    async fn name(&self) -> &String {
        &self.name
    }

    async fn description(&self) -> &Option<String> {
        &self.description
    }

    /// Price in paise (integer minor units). Use formatted for display.
    async fn amount_paise(&self) -> String {
        self.amount_paise.to_string()
    }

    async fn formatted(&self) -> &String {
        &self.formatted
    }

    async fn stock_quantity(&self) -> FieldResult<Option<String>> {
        crate::resolvers::product::handlers::get_stock_for_product(&self.product_id)
            .await
            .map_err(|e| e.into())
    }

    async fn category_id(&self) -> &Option<String> {
        &self.category_id
    }

    async fn sku(&self, context: &crate::Context) -> Option<&str> {
        if context.is_admin() && !context.account_deactivated() {
            self.sku.as_deref()
        } else {
            None
        }
    }

    async fn slug(&self) -> &Option<String> {
        &self.slug
    }

    async fn fabric(&self) -> &Option<String> {
        &self.fabric
    }

    async fn weave(&self) -> &Option<String> {
        &self.weave
    }

    async fn occasion(&self) -> Option<String> {
        let names = self.occasions().await;
        if names.is_empty() {
            None
        } else {
            Some(names.join(", "))
        }
    }

    async fn occasions(&self) -> Vec<String> {
        let value = self.occasion.as_deref().unwrap_or("").trim();
        if value.is_empty() {
            return vec![];
        }
        serde_json::from_str::<Vec<String>>(value).unwrap_or_else(|_| vec![value.to_string()])
    }

    async fn has_blouse_piece(&self) -> &Option<bool> {
        &self.has_blouse_piece
    }

    async fn care_instructions(&self) -> &Option<String> {
        &self.care_instructions
    }

    async fn product_status_id(&self) -> &Option<String> {
        &self.product_status_id
    }

    async fn meta_title(&self) -> &Option<String> {
        &self.meta_title
    }

    async fn meta_description(&self) -> &Option<String> {
        &self.meta_description
    }

    /// Most pieces that one order may hold, all sizes and colours together. Empty = no limit.
    async fn max_per_order(&self) -> Option<i32> {
        self.max_per_order
    }

    async fn category_details(&self) -> FieldResult<Vec<Category>> {
        crate::resolvers::category::handlers::search_category(SearchCategory {
            category_id: self.category_id.as_ref().map(|val| val.to_string()),
            name: None,
        })
        .await
        .map_err(|e| e.into())
    }

    async fn images(&self) -> FieldResult<Vec<ProductImage>> {
        crate::resolvers::product_images::handlers::search_product_image(SearchProductImage {
            product_id: Some(self.product_id.to_string()),
            image_id: None,
            alt_text: None,
        })
        .await
        .map_err(|e| e.into())
    }

    /// Sizes with quantity for this product. Empty = free size (hide size selector).
    async fn variant_stock(
        &self,
        include_all: Option<bool>,
    ) -> FieldResult<Vec<ProductVariantStock>> {
        crate::resolvers::product::handlers::get_variant_stock_for_product(
            &self.product_id,
            include_all.unwrap_or(false),
        )
        .await
        .map_err(|e| e.into())
    }
}

#[graphql_object]
#[graphql(description = "Size and quantity for storefront")]
impl ProductVariantStock {
    fn color_name(&self) -> Option<&str> {
        self.color_name.as_deref()
    }
    fn reorder_level(&self) -> i32 {
        self.reorder_level
    }
    fn color_id(&self) -> Option<&str> {
        self.color_id.as_deref()
    }
    fn additional_price_paise(&self) -> &str {
        &self.additional_price_paise
    }
    fn variant_id(&self) -> &str {
        &self.variant_id
    }
    fn size_id(&self) -> &str {
        &self.size_id
    }
    fn size_name(&self) -> &str {
        &self.size_name
    }
    fn quantity(&self) -> i32 {
        self.quantity
    }
}

#[derive(GraphQLInputObject, Default, Debug)]
#[graphql(description = "New Product Data")]
pub struct NewProduct {
    pub product_code: String,
    pub cost_price_paise: String,
    pub name: String,
    pub description: String,
    /// Price in paise (e.g. 49900 = ₹499.00)
    pub price_paise: String,
    /// Legacy product-level stock; now managed via variants. Optional to avoid forcing clients to send it.
    pub stock_quantity: Option<String>,
    pub category_id: String,
    pub slug: Option<String>,
    pub fabric: Option<String>,
    pub weave: Option<String>,
    pub occasion: Option<String>,
    pub has_blouse_piece: Option<bool>,
    pub care_instructions: Option<String>,
    pub product_status_id: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    /// Most pieces that one order may hold. Leave it out for no limit.
    pub max_per_order: Option<i32>,
    pub details: Option<ProductCreationDetailsInput>,
}

#[derive(GraphQLInputObject, Debug)]
pub struct ProductCreationDetailsInput {
    pub image_keys: Vec<String>,
    pub variants: Vec<ProductCreationVariantInput>,
    pub mood_ids: Vec<String>,
}

#[derive(GraphQLInputObject, Debug)]
pub struct ProductCreationVariantInput {
    pub size_id: String,
    pub color_id: Option<String>,
    pub additional_price_paise: Option<String>,
    pub quantity_available: String,
    pub reorder_level: Option<String>,
}

#[derive(Default, Debug, Clone, GraphQLInputObject)]
pub struct SearchProduct {
    pub url_key: Option<String>,
    pub product_id: Option<String>,
    pub name: Option<String>,
    pub name_or_sku: Option<String>,
    pub description: Option<String>,
    /// Min price in paise (inclusive)
    pub starting_price_paise: Option<String>,
    /// Max price in paise (inclusive)
    pub ending_price_paise: Option<String>,
    pub stock_quantity: Option<String>,
    pub category_id: Option<String>,
    pub fabric: Option<String>,
    pub weave: Option<String>,
    pub occasion: Option<String>,
    /// Filter by product status id (e.g. 1=Draft, 2=Active, 3=Archived)
    pub product_status_id: Option<String>,
    /// Filter by mood: only products linked to this mood (mood id)
    pub mood_id: Option<String>,
    /// Maximum number of results to return (default: all)
    pub limit: Option<String>,
    /// Number of results to skip for pagination
    pub offset: Option<String>,
}

#[derive(Default, Debug, Clone, GraphQLInputObject)]
#[graphql(description = "Get related products for a given product")]
pub struct GetRelatedProducts {
    pub product_id: String,
    /// Maximum number of related products to return (backend applies its own sensible default).
    pub limit: Option<String>,
}

#[derive(Default, Debug, Clone, GraphQLInputObject)]
pub struct ProductMutation {
    pub product_code: Option<String>,
    pub cost_price_paise: String,
    pub product_id: String,
    pub name: String,
    pub description: String,
    pub price_paise: String,
    /// Legacy product-level stock; now managed via variants. Optional to avoid forcing clients to send it.
    pub stock_quantity: Option<String>,
    pub category_id: String,
    pub slug: Option<String>,
    pub fabric: Option<String>,
    pub weave: Option<String>,
    pub occasion: Option<String>,
    pub has_blouse_piece: Option<bool>,
    pub care_instructions: Option<String>,
    pub product_status_id: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    /// Most pieces that one order may hold. Leave it out to keep what is saved; 0 removes the limit.
    pub max_per_order: Option<i32>,
}

#[derive(juniper::GraphQLObject)]
pub struct AdminProductCost {
    pub product_id: String,
    pub cost_price_paise: String,
}

/// Result of permanentlyDeleteProduct — distinct from the returned `Product` shape of
/// `deleteProduct` since this reports what was actually purged, not the (now-gone) product.
#[derive(Default, Debug, Clone)]
pub struct PermanentlyDeleteProductResult {
    pub product_id: String,
    pub name: String,
    pub variants_deleted: String,
    pub images_deleted: String,
    /// Count of images whose R2 object couldn't be deleted — the product is fully gone from
    /// the DB regardless; this is a storage-hygiene signal only, never a failure indicator.
    pub images_purge_failed: String,
}

#[graphql_object]
#[graphql(description = "Outcome of permanently deleting a product")]
impl PermanentlyDeleteProductResult {
    async fn product_id(&self) -> &String {
        &self.product_id
    }
    async fn name(&self) -> &String {
        &self.name
    }
    async fn variants_deleted(&self) -> &String {
        &self.variants_deleted
    }
    async fn images_deleted(&self) -> &String {
        &self.images_deleted
    }
    async fn images_purge_failed(&self) -> &String {
        &self.images_purge_failed
    }
}

#[cfg(test)]
mod sku_privacy_tests {
    use super::*;
    use crate::{AuthSource, Context, JWKSet};

    #[tokio::test]
    async fn exposes_multiple_occasions_and_a_readable_legacy_display_value() {
        let product = Product {
            occasion: Some(r#"["Wedding","Festive"]"#.into()),
            ..Default::default()
        };
        assert_eq!(product.occasions().await, vec!["Wedding", "Festive"]);
        assert_eq!(
            product.occasion().await.as_deref(),
            Some("Wedding, Festive")
        );
        let legacy = Product {
            occasion: Some("Wedding".into()),
            ..Default::default()
        };
        assert_eq!(legacy.occasions().await, vec!["Wedding"]);
    }

    #[tokio::test]
    async fn sku_with_internal_cost_is_visible_only_to_admins() {
        let product = Product {
            sku: Some("SDB_C003_0056_A1042".into()),
            ..Default::default()
        };
        let mut context = Context {
            jwks: JWKSet { keys: vec![] },
            redis_url: None,
            auth: None,
            request_id: None,
            idempotency_key: None,
            client_action: None,
            guest_session_id: None,
            jwt_subject: None,
            admin_authorized: Some(false),
            admin_resolution_source: None,
            account_status: None,
        };
        for auth in [
            None,
            Some(AuthSource::Session("guest".into())),
            Some(AuthSource::Jwt("customer".into())),
            Some(AuthSource::InternalCustomer("1".into())),
            Some(AuthSource::InternalService),
        ] {
            context.auth = auth;
            assert_eq!(product.sku(&context).await, None);
        }
        context.auth = Some(AuthSource::Jwt("admin".into()));
        context.admin_authorized = Some(true);
        assert_eq!(product.sku(&context).await, Some("SDB_C003_0056_A1042"));
        context.account_status = Some("suspended".into());
        assert_eq!(product.sku(&context).await, None);
    }
}
