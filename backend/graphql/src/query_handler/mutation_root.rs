use super::admin_roles;
use super::query_root;
use super::Context;
use crate::resolvers::{
    app_settings::{
        self,
        schema::{AbandonedCartSettings, UpdateAbandonedCartSettingsInput},
    },
    cart::{
        self,
        schema::{Cart, CartMutation, DeleteCartItem, NewCart},
    },
    category::{
        self,
        schema::{Category, CategoryMutation, NewCategory},
    },
    colors::{
        self,
        schema::{Color, ColorMutation, DeleteColorInput, NewColor, SearchColorInput},
    },
    coupons::{
        self,
        schema::{
            ApplyCoupon, Coupon, CouponAdmin, CreateCouponInput, DeleteCouponAdminInput,
            UpdateCouponInput,
        },
    },
    event_logs::{
        self,
        schema::{
            DeleteEventLogInput, EventLog, EventLogMutation, NewEventLog, SearchEventLogInput,
        },
    },
    exchanges::{
        self,
        schema::{
            AdminMarkExchangeReceivedInput, AdminUpdateExchangeStatusInput, ExchangeRequest,
            RequestExchangeInput, ScheduleExchangePickupInput, SyncExchangePickupInput,
        },
    },
    fabrics::{
        self,
        schema::{DeleteFabricInput, Fabric, FabricMutation, NewFabric, SearchFabricInput},
    },
    inventory::{
        self,
        schema::{InventoryItem, InventoryItemMutation, NewInventoryItem},
    },
    inventory_logs::{
        self,
        schema::{DeleteInventoryLogInput, InventoryLog, InventoryLogMutation, NewInventoryLog},
    },
    newsletter_subscribers::{
        self,
        schema::{
            DeleteNewsletterSubscriberInput, NewNewsletterSubscriber, NewsletterCampaign,
            NewsletterSubscriber, NewsletterSubscriberMutation, SearchNewsletterCampaignInput,
            SearchNewsletterSubscriberInput, SendNewsletterCampaignInput,
            UnsubscribeNewsletterInput,
        },
    },
    occasions::{
        self,
        schema::{
            DeleteOccasionInput, NewOccasion, Occasion, OccasionMutation, SearchOccasionInput,
        },
    },
    order_details::{
        self,
        schema::{NewOrderDetails, OrderDetails, OrderDetailsMutation},
    },
    order_events::{
        self,
        schema::{NewOrderEvent, OrderEvent},
    },
    orders::{
        self,
        schema::{
            AdminMarkOrderDeliveredInput, AdminMarkOrderShippedInput, CancelOrderItemsInput,
            CreateOrderInput, NewOrder, Order, OrderMutation, PickupTargetUpdateResult,
            PlaceOrderAdminInput, UpdatePickupTargetInput,
        },
    },
    payment_intents::{
        self,
        schema::{
            CapturePayment, NewPaymentIntent, PaymentIntent, VerifyRazorpayPaymentInput,
            VerifyRazorpayPaymentResult,
        },
    },
    product::{
        self,
        schema::{NewProduct, PermanentlyDeleteProductResult, Product, ProductMutation},
    },
    product_images::{
        self,
        schema::{ConfirmImageUpload, ProductImage, ProductImageMutation, SyncProductImagesInput},
    },
    product_mood_mappings::{
        self,
        schema::{
            DeleteProductMoodMappingInput, NewProductMoodMapping, ProductMoodMapping,
            SearchProductMoodMappingInput,
        },
    },
    product_moods::{
        self,
        schema::{DeleteProductMoodInput, NewProductMood, ProductMood, ProductMoodMutation},
    },
    product_variants::{
        self,
        schema::{
            DeleteProductVariantInput, NewProductVariant, ProductVariant, ProductVariantMutation,
        },
    },
    refunds::{
        self,
        schema::{
            NewRefund, Refund, ResolveNeedsReviewInput, ResolveRefundAttemptNeedsReviewInput,
        },
    },
    // Unused while the request_return/admin_mark_return_received/admin_update_return_status
    // mutations below are commented out — restore alongside them.
    // returns::{
    //     self,
    //     schema::{
    //         AdminMarkReturnReceivedInput, AdminUpdateReturnStatusInput, RequestReturnInput,
    //         ReturnRequest,
    //     },
    // },
    reviews::{
        self,
        schema::{NewReview, Review, ReviewMutation},
    },
    shipments::{
        self,
        schema::{NewShipment, Shipment, UpdateShipment},
    },
    shipping_addresses::{
        self,
        schema::{NewShippingAddress, ShippingAddress, ShippingAddressMutation},
    },
    shipping_methods::{
        self,
        schema::{NewShippingMethod, ShippingMethod, ShippingMethodMutation},
    },
    sizes::{
        self,
        schema::{DeleteSizeInput, NewSize, SearchSizeInput, Size, SizeMutation},
    },
    transactions::{
        self,
        schema::{
            DeleteTransactionInput, NewTransaction, SearchTransactionInput, Transaction,
            TransactionMutation,
        },
    },
    user_activities::{
        self,
        schema::{
            DeleteUserActivityInput, NewUserActivity, SearchUserActivityInput, UserActivity,
            UserActivityMutation,
        },
    },
    user_roles::{
        self,
        schema::{
            DeleteUserRoleInput, NewUserRole, SearchUserRoleInput, UserRole, UserRoleMutation,
        },
    },
    users::{
        self,
        schema::{
            DeleteUserInput, NewUser, RecordSecurityAuditEventInput, SetUserStatusInput,
            UpdateUserInput, User,
        },
    },
    utils::parse_i64,
    weaves::{
        self,
        schema::{DeleteWeaveInput, NewWeave, SearchWeaveInput, Weave, WeaveMutation},
    },
    wishlist::{
        self,
        schema::{DeleteWishlistItem, NewWishlistItem, WishlistItem},
    },
};
use juniper::FieldResult;
use juniper::IntoFieldError;
use tracing::{info, instrument, warn};

pub struct MutationRoot;

/// Deactivated/suspended accounts (`setUserStatus`) are rejected here, ahead of the specific
/// `jwt_user_id`/`is_admin` check each caller does — this is the one choke point every
/// JWT-gated mutation goes through, so an admin turning off an account actually blocks it
/// rather than just labeling it.
fn require_not_deactivated(context: &Context) -> Result<(), juniper::FieldError> {
    if context.account_deactivated() {
        return Err(juniper::FieldError::new(
            "This account has been deactivated. Contact support if you believe this is a mistake.",
            juniper::Value::null(),
        ));
    }
    Ok(())
}

fn require_jwt(context: &Context) -> Result<&str, juniper::FieldError> {
    require_not_deactivated(context)?;
    context.jwt_user_id().ok_or_else(|| {
        juniper::FieldError::new("Login required for this operation", juniper::Value::null())
    })
}

fn require_customer_actor(context: &Context) -> Result<&str, juniper::FieldError> {
    require_not_deactivated(context)?;
    context.jwt_user_id().ok_or_else(|| {
        juniper::FieldError::new("Login required for this operation", juniper::Value::null())
    })
}

fn require_admin(context: &Context) -> Result<(), juniper::FieldError> {
    require_not_deactivated(context)?;
    if context.is_admin() {
        Ok(())
    } else {
        crate::metrics::record_admin_authz_denied_total();
        let reason = if context.jwt_user_id().is_none() {
            "not_jwt"
        } else if context.admin_resolution_source() == Some("env_fallback") {
            "fallback_not_admin"
        } else {
            "not_admin"
        };
        crate::metrics::record_admin_authz_denied_reason_total(reason);
        Err(juniper::FieldError::new(
            "Admin authorization required",
            juniper::Value::null(),
        ))
    }
}

fn require_admin_or_internal_service(context: &Context) -> Result<(), juniper::FieldError> {
    require_not_deactivated(context)?;
    if context.is_admin() || matches!(&context.auth, Some(super::AuthSource::InternalService)) {
        Ok(())
    } else {
        crate::metrics::record_admin_authz_denied_total();
        let reason = match &context.auth {
            Some(super::AuthSource::InternalService) => "internal_service",
            Some(super::AuthSource::Jwt(_)) | Some(super::AuthSource::InternalCustomer(_)) => {
                "not_admin"
            }
            _ => "not_privileged",
        };
        crate::metrics::record_admin_authz_denied_reason_total(reason);
        Err(juniper::FieldError::new(
            "Privileged authorization required",
            juniper::Value::null(),
        ))
    }
}

async fn ensure_customer_owns_shipping_address(
    context: &Context,
    shipping_address_id: &str,
) -> Result<(), juniper::FieldError> {
    if context.is_admin() {
        return Ok(());
    }
    let uid = require_jwt(context)?.to_string();
    let rows = shipping_addresses::handlers::get_shipping_addresses()
        .await
        .map_err(|e| e.into_field_error())?;

    let belongs_to_user = rows.into_iter().any(|row| {
        row.shipping_address_id == shipping_address_id
            && row.user_id.as_deref() == Some(uid.as_str())
    });
    if belongs_to_user {
        Ok(())
    } else {
        Err(juniper::FieldError::new(
            "Shipping address not found for current user",
            juniper::Value::null(),
        ))
    }
}

async fn ensure_customer_owns_review(
    context: &Context,
    review_id: &str,
) -> Result<(), juniper::FieldError> {
    if context.is_admin() {
        return Ok(());
    }
    let uid = require_jwt(context)?.to_string();
    let rows = reviews::handlers::search_review(crate::resolvers::reviews::schema::SearchReview {
        review_id: Some(review_id.to_string()),
        ..Default::default()
    })
    .await
    .map_err(|e| e.into_field_error())?;
    let owns = rows
        .iter()
        .any(|r| r.review_id == review_id && r.user_id == uid);
    if owns {
        Ok(())
    } else {
        Err(juniper::FieldError::new(
            "Review not found for current user",
            juniper::Value::null(),
        ))
    }
}

fn bind_cart_scope(
    context: &Context,
    requested_user_id: &str,
    requested_session_id: Option<String>,
) -> Result<(String, Option<String>), juniper::FieldError> {
    require_not_deactivated(context)?;
    if context.is_admin() {
        return Ok((requested_user_id.to_string(), requested_session_id));
    }

    if let Some(uid) = context.jwt_user_id() {
        return Ok((uid.to_string(), None));
    }

    if matches!(&context.auth, Some(super::AuthSource::Session(_))) {
        let sid = context.guest_session_id().ok_or_else(|| {
            juniper::FieldError::new(
                "Validated guest session is required for guest cart operations",
                juniper::Value::null(),
            )
        })?;
        return Ok((String::new(), Some(sid.to_string())));
    }

    // Only the storefront's own server may name whose cart it means.
    if matches!(&context.auth, Some(super::AuthSource::InternalService)) {
        return Ok((requested_user_id.to_string(), requested_session_id));
    }
    Err(query_root::cart_login_required())
}

#[juniper::graphql_object(Context = Context)]
impl MutationRoot {
    // Cart
    #[instrument(skip_all, err(Debug))]
    async fn add_cart_item(context: &Context, mut cart_item: NewCart) -> FieldResult<Vec<Cart>> {
        let (user_id, session_id) =
            bind_cart_scope(context, &cart_item.user_id, cart_item.session_id.clone())?;
        cart_item.user_id = user_id;
        cart_item.session_id = session_id;
        crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "add_cart_item",
            context.idempotency_key(),
            || async move { cart::handlers::add_cart_item(cart_item).await },
        )
        .await
        .map_err(|e| e.into_field_error())
    }

    /// Merges the caller's guest (session-scoped) cart into their now-authenticated
    /// account — call right after login, passing the guest session id that was in
    /// use beforehand. Requires login; `user_id` is always taken from the JWT, not
    /// from client input.
    #[instrument(skip_all, err(Debug))]
    async fn merge_cart(context: &Context, session_id: String) -> FieldResult<Vec<Cart>> {
        let uid = require_jwt(context)?.to_string();
        cart::handlers::merge_cart(uid, session_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// P2 Abandoned cart: enqueue abandoned-cart events (typically from a cron/scheduler).
    /// Returns the number of events enqueued.
    #[instrument(skip_all, err(Debug))]
    async fn enqueue_abandoned_cart(
        context: &Context,
        delay_hours: Option<String>,
    ) -> FieldResult<i32> {
        require_admin_or_internal_service(context)?;
        let resp = cart::handlers::enqueue_abandoned_cart(delay_hours)
            .await
            .map_err(|e| e.into_field_error())?;
        Ok(resp.enqueued_count)
    }

    // Users
    #[instrument(skip_all, err(Debug))]
    async fn create_user(context: &Context, mut input: NewUser) -> FieldResult<Vec<User>> {
        // The email, phone and Google id in the input are unverified, so customers must not
        // supply them; the storefront server registers customers after Google verified them.
        if !context.is_admin() {
            if !matches!(&context.auth, Some(super::AuthSource::InternalService)) {
                return Err(juniper::FieldError::new(
                    "Admin or internal auth required for user onboarding",
                    juniper::Value::null(),
                ));
            }
            input.role_id = None;
        }
        users::handlers::create_user(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_user(context: &Context, mut input: UpdateUserInput) -> FieldResult<Vec<User>> {
        if !context.is_admin() {
            let uid = require_customer_actor(context)?.to_string();
            if input.user_id != uid {
                return Err(juniper::FieldError::new(
                    "Customers can only update their own profile",
                    juniper::Value::null(),
                ));
            }
            input.user_id = uid;
            // Least-privilege: a self-service profile update must never smuggle in
            // account/security fields — only name/address/phone/gender/DOB are customer-editable.
            input.role_id = None;
            input.username = None;
            input.email = None;
            input.password_plain = None;
            input.google_sub = None;
        }
        let updated = users::handlers::update_user(input).await;
        if context.is_admin() {
            admin_roles::forget_all();
        }
        updated.map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_user(context: &Context, input: DeleteUserInput) -> FieldResult<Vec<User>> {
        // By design, customers cannot delete their own account.
        require_admin(context)?;
        let deleted = users::handlers::delete_user(input).await;
        admin_roles::forget_all();
        deleted.map_err(|e| e.into_field_error())
    }

    /// Admin-only: activate/deactivate/suspend a user account. A deactivated/suspended
    /// account's future JWT-authenticated requests are rejected at the auth gate (see
    /// `admin_roles::resolve_admin_from_db` and `require_jwt` below) — not just a cosmetic
    /// label. No customer self-service path; account status is an admin action only.
    #[instrument(skip_all, err(Debug))]
    async fn set_user_status(
        context: &Context,
        input: SetUserStatusInput,
    ) -> FieldResult<Vec<User>> {
        require_admin(context)?;
        let changed = users::handlers::set_user_status(input).await;
        admin_roles::forget_all();
        changed.map_err(|e| e.into_field_error())
    }

    /// P2 security audit hook (e.g. secrets rotation).
    #[instrument(skip_all, err(Debug))]
    async fn record_security_audit_event(
        context: &Context,
        input: RecordSecurityAuditEventInput,
    ) -> FieldResult<bool> {
        require_admin_or_internal_service(context)?;
        users::handlers::record_security_audit_event(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_cart_item(
        context: &Context,
        mut delete: DeleteCartItem,
    ) -> FieldResult<Vec<Cart>> {
        let (user_id, session_id) =
            bind_cart_scope(context, &delete.user_id, delete.session_id.clone())?;
        delete.user_id = user_id;
        delete.session_id = session_id;
        crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "delete_cart_item",
            context.idempotency_key(),
            || async move { cart::handlers::delete_cart_item(delete).await },
        )
        .await
        .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_cart_item(
        context: &Context,
        mut cart_item: CartMutation,
    ) -> FieldResult<Vec<Cart>> {
        let (user_id, session_id) =
            bind_cart_scope(context, &cart_item.user_id, cart_item.session_id.clone())?;
        cart_item.user_id = user_id;
        cart_item.session_id = session_id;
        crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "update_cart_item",
            context.idempotency_key(),
            || async move { cart::handlers::update_cart_item(cart_item).await },
        )
        .await
        .map_err(|e| e.into_field_error())
    }

    // Product
    #[instrument(skip_all, err(Debug))]
    async fn create_product(context: &Context, product: NewProduct) -> FieldResult<Vec<Product>> {
        require_admin(context)?;
        product::handlers::create_product(product)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_product(context: &Context, product_id: String) -> FieldResult<Vec<Product>> {
        require_admin(context)?;
        product::handlers::delete_product(product_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Soft delete — sets the product's status to "archived" (resolved server-side, never a
    /// hardcoded id). Reversible via `activateProduct` below.
    #[instrument(skip_all, err(Debug))]
    async fn archive_product(context: &Context, product_id: String) -> FieldResult<Vec<Product>> {
        require_admin(context)?;
        product::handlers::archive_product(product_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Reverses `archiveProduct` — sets the product's status back to "active" (resolved
    /// server-side, never a hardcoded id). Touches nothing else on the product.
    #[instrument(skip_all, err(Debug))]
    async fn activate_product(context: &Context, product_id: String) -> FieldResult<Vec<Product>> {
        require_admin(context)?;
        product::handlers::activate_product(product_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin-only: irreversible hard delete — cascades variants/inventory/cart/reviews/
    /// wishlist/images, purges images from R2, and refuses outright if the product has real
    /// order history (archive it instead). Distinct from `deleteProduct` above, which is
    /// unused today and would simply fail on any real product.
    #[instrument(skip_all, err(Debug))]
    async fn permanently_delete_product(
        context: &Context,
        product_id: String,
    ) -> FieldResult<PermanentlyDeleteProductResult> {
        require_admin(context)?;
        product::handlers::permanently_delete_product(product_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_product(
        context: &Context,
        product: ProductMutation,
    ) -> FieldResult<Vec<Product>> {
        require_admin(context)?;
        product::handlers::update_product(product)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Category
    #[instrument(skip_all, err(Debug))]
    async fn create_category(
        context: &Context,
        category: NewCategory,
    ) -> FieldResult<Vec<Category>> {
        require_admin(context)?;
        category::handlers::create_category(category)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_category(context: &Context, category_id: String) -> FieldResult<Vec<Category>> {
        require_admin(context)?;
        category::handlers::delete_category(category_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_category(
        context: &Context,
        category: CategoryMutation,
    ) -> FieldResult<Vec<Category>> {
        require_admin(context)?;
        category::handlers::update_category(category)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Order
    #[instrument(skip_all, err(Debug))]
    async fn place_order(context: &Context, order: NewOrder) -> FieldResult<Vec<Order>> {
        // Checkout requires a full login (JWT). Guest sessions (X-Session-Id only) are not
        // allowed to place orders — the client must authenticate first.
        let user_id = context
            .jwt_user_id()
            .ok_or_else(|| {
                juniper::FieldError::new("Login required to place an order", juniper::Value::null())
            })?
            .to_string();

        let request_id = context.request_id().map(|s| s.to_string());
        let idempotency_key = context.idempotency_key().map(|s| s.to_string());
        let user_id_for_grpc = user_id.clone();
        info!(
            request_id = ?context.request_id(),
            client_action = ?context.client_action(),
            user_id = %user_id,
            auth_mode = %context.auth_mode(),
            shipping_address_id = %order.shipping_address_id,
            has_coupon_code = order.coupon_code.as_ref().map(|c| !c.trim().is_empty()).unwrap_or(false),
            has_idempotency_key = context.idempotency_key().is_some(),
            "checkout.place_order.start"
        );
        let result = crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "place_order",
            context.idempotency_key(),
            || async move {
                orders::handlers::place_order(
                    order,
                    user_id_for_grpc,
                    request_id.as_deref(),
                    idempotency_key.as_deref(),
                )
                .await
            },
        )
        .await;
        let reason = result.as_ref().err().map(|e| {
            let s = e.to_string();
            if s.contains("Insufficient stock") || s.contains("inventory") {
                "insufficient_stock"
            } else if s.contains("Unavailable") || s.contains("idempotency") {
                "idempotency"
            } else {
                "error"
            }
        });
        crate::metrics::record_place_order_total(result.is_ok(), reason);
        if let Err(ref e) = result {
            warn!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                user_id = %user_id,
                auth_mode = %context.auth_mode(),
                has_idempotency_key = context.idempotency_key().is_some(),
                error = %e,
                "checkout.place_order.failed"
            );
        } else {
            info!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                user_id = %user_id,
                auth_mode = %context.auth_mode(),
                "checkout.place_order.success"
            );
        }
        result.map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn create_order_details(
        context: &Context,
        order_details: NewOrderDetails,
    ) -> FieldResult<Vec<OrderDetails>> {
        require_admin_or_internal_service(context)?;
        order_details::handlers::create_order_detail(order_details)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_order_detail(
        context: &Context,
        order_detail: OrderDetailsMutation,
    ) -> FieldResult<Vec<OrderDetails>> {
        require_admin_or_internal_service(context)?;
        order_details::handlers::update_order_detail(order_detail)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Cancels the order (status → `cancelled`). Admins may cancel any order; customers only their own.
    #[instrument(skip_all, err(Debug))]
    async fn delete_order(context: &Context, order_id: String) -> FieldResult<Vec<Order>> {
        let acting_user_id = if context.is_admin() {
            None
        } else {
            let uid = require_jwt(context)?;
            Some(
                crate::resolvers::utils::parse_i64(uid, "user_id")
                    .map_err(|e| e.into_field_error())?,
            )
        };
        orders::handlers::delete_order(order_id, acting_user_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Cancels specific order lines. Updates order status to partially_cancelled/cancelled and runs unified settlement.
    #[instrument(skip_all, err(Debug))]
    async fn cancel_order_items(
        context: &Context,
        input: CancelOrderItemsInput,
    ) -> FieldResult<Vec<Order>> {
        let acting_user_id = if context.is_admin() {
            None
        } else {
            let uid = require_jwt(context)?;
            Some(
                crate::resolvers::utils::parse_i64(uid, "user_id")
                    .map_err(|e| e.into_field_error())?,
            )
        };
        orders::handlers::cancel_order_items(input, acting_user_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Temporarily disabled (2026-09-12) to test the new exchange flow in isolation — these
    // three fields are removed from the schema entirely while disabled (not just gated at
    // runtime), matching the frontend-side disable in profile-authenticated-content.tsx.
    // Uncomment to re-enable; nothing else references these three methods.
    /*
    #[instrument(skip_all, err(Debug))]
    async fn request_return(
        context: &Context,
        input: RequestReturnInput,
    ) -> FieldResult<Vec<ReturnRequest>> {
        let uid = require_jwt(context)?.to_string();
        query_root::ensure_customer_can_access_order(context, &input.order_id).await?;
        returns::handlers::request_return(input, uid)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn admin_mark_return_received(
        context: &Context,
        input: AdminMarkReturnReceivedInput,
    ) -> FieldResult<Vec<ReturnRequest>> {
        require_admin(context)?;
        returns::handlers::admin_mark_return_received(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn admin_update_return_status(
        context: &Context,
        input: AdminUpdateReturnStatusInput,
    ) -> FieldResult<Vec<ReturnRequest>> {
        require_admin(context)?;
        returns::handlers::admin_update_return_status(input)
            .await
            .map_err(|e| e.into_field_error())
    }
    */

    /// Category-scoped exchange (same product, different size/colour, exact same price) —
    /// distinct from the refund-only `requestReturn` above.
    #[instrument(skip_all, err(Debug))]
    async fn request_exchange(
        context: &Context,
        input: RequestExchangeInput,
    ) -> FieldResult<Vec<ExchangeRequest>> {
        let uid = require_jwt(context)?.to_string();
        query_root::ensure_customer_can_access_order(context, &input.order_id).await?;
        exchanges::handlers::request_exchange(input, uid)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: mark the original item received and create the $0 replacement order.
    #[instrument(skip_all, err(Debug))]
    async fn admin_mark_exchange_received(
        context: &Context,
        input: AdminMarkExchangeReceivedInput,
    ) -> FieldResult<Vec<ExchangeRequest>> {
        require_admin(context)?;
        exchanges::handlers::admin_mark_exchange_received(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn admin_update_exchange_status(
        context: &Context,
        input: AdminUpdateExchangeStatusInput,
    ) -> FieldResult<Vec<ExchangeRequest>> {
        require_admin(context)?;
        exchanges::handlers::admin_update_exchange_status(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: book the reverse-pickup shipment via Shiprocket. Deliberately separate from
    /// adminUpdateExchangeStatus so approving an exchange never itself dispatches a real
    /// courier request — a distinct explicit click.
    #[instrument(skip_all, err(Debug))]
    async fn schedule_exchange_pickup(
        context: &Context,
        input: ScheduleExchangePickupInput,
    ) -> FieldResult<Vec<ExchangeRequest>> {
        require_admin(context)?;
        exchanges::handlers::schedule_exchange_pickup(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: refresh the reverse-pickup shipment's tracking; auto-completes the exchange
    /// (restores stock, creates the replacement order) once Shiprocket reports it delivered
    /// to the warehouse.
    #[instrument(skip_all, err(Debug))]
    async fn sync_exchange_pickup(
        context: &Context,
        input: SyncExchangePickupInput,
    ) -> FieldResult<Vec<ExchangeRequest>> {
        require_admin(context)?;
        exchanges::handlers::sync_exchange_pickup(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_order(context: &Context, order: OrderMutation) -> FieldResult<Vec<Order>> {
        require_admin(context)?;
        orders::handlers::update_order(order)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Low-level admin order creation (bypasses high-level checkout flow).
    #[instrument(skip_all, err(Debug))]
    async fn create_order_admin(
        context: &Context,
        input: CreateOrderInput,
    ) -> FieldResult<Vec<Order>> {
        require_admin(context)?;
        orders::handlers::create_order_admin(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: place a full order on a customer's behalf (phone/in-person sale, etc.) in one call
    /// — mirrors real checkout's COD path exactly (order + line items + immediate
    /// confirm/capture/invoice/order_event). Never triggers a live Razorpay step for either
    /// payment method.
    #[instrument(skip_all, err(Debug))]
    async fn place_order_admin(
        context: &Context,
        input: PlaceOrderAdminInput,
    ) -> FieldResult<Vec<Order>> {
        require_admin(context)?;
        orders::handlers::place_order_admin(input, context.idempotency_key())
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: mark order shipped (creates shipment and updates status with enforced transitions).
    #[instrument(skip_all, err(Debug))]
    async fn admin_mark_order_shipped(
        context: &Context,
        input: AdminMarkOrderShippedInput,
    ) -> FieldResult<bool> {
        require_admin(context)?;
        orders::handlers::admin_mark_order_shipped(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: mark order delivered with enforced transitions.
    #[instrument(skip_all, err(Debug))]
    async fn admin_mark_order_delivered(
        context: &Context,
        input: AdminMarkOrderDeliveredInput,
    ) -> FieldResult<bool> {
        require_admin(context)?;
        orders::handlers::admin_mark_order_delivered(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: adjust pickup target timestamp for operations planning.
    #[instrument(skip_all, err(Debug))]
    async fn update_pickup_target(
        context: &Context,
        input: UpdatePickupTargetInput,
    ) -> FieldResult<PickupTargetUpdateResult> {
        require_admin(context)?;
        let actor = context.user_id().map(std::string::ToString::to_string);
        orders::handlers::update_pickup_target(input, actor)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Wishlist
    #[instrument(skip_all, err(Debug))]
    async fn add_wishlist_item(
        context: &Context,
        mut wishlist: NewWishlistItem,
    ) -> FieldResult<Vec<WishlistItem>> {
        if !context.is_admin() {
            wishlist.user_id = require_jwt(context)?.to_string();
        }
        wishlist::handlers::add_wishlist_item(wishlist)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_wishlist_item(
        context: &Context,
        mut delete: DeleteWishlistItem,
    ) -> FieldResult<Vec<WishlistItem>> {
        if !context.is_admin() {
            delete.user_id = require_jwt(context)?.to_string();
        }
        wishlist::handlers::delete_wishlist_item(delete)
            .await
            .map_err(|e| e.into_field_error())
    }

    // PaymentIntents
    #[instrument(skip_all, err(Debug))]
    async fn create_payment_intent(
        context: &Context,
        mut input: NewPaymentIntent,
    ) -> FieldResult<Vec<PaymentIntent>> {
        if matches!(&context.auth, Some(super::AuthSource::InternalService)) {
            // Internal services may act without a customer identity; preserve explicit input.
        } else if !context.is_admin() {
            let uid = require_customer_actor(context)?.to_string();
            query_root::ensure_customer_can_access_order(context, &input.order_id).await?;
            input.user_id = uid;
        }
        info!(
            request_id = ?context.request_id(),
            client_action = ?context.client_action(),
            auth_mode = %context.auth_mode(),
            user_id = %input.user_id,
            order_id = %input.order_id,
            amount_paise = %input.amount_paise,
            has_idempotency_key = context.idempotency_key().is_some(),
            "checkout.create_payment_intent.start"
        );
        let request_id = context.request_id().map(|s| s.to_string());
        let result =
            payment_intents::handlers::create_payment_intent(input, request_id.as_deref()).await;
        if let Err(ref e) = result {
            warn!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                auth_mode = %context.auth_mode(),
                error = %e,
                "checkout.create_payment_intent.failed"
            );
        } else {
            info!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                auth_mode = %context.auth_mode(),
                "checkout.create_payment_intent.success"
            );
        }
        result.map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn capture_payment(
        context: &Context,
        input: CapturePayment,
    ) -> FieldResult<Vec<PaymentIntent>> {
        require_admin_or_internal_service(context)?;
        let request_id = context.request_id().map(|s| s.to_string());
        let result = crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "capture_payment",
            context.idempotency_key(),
            || async move {
                payment_intents::handlers::capture_payment(input, request_id.as_deref()).await
            },
        )
        .await;
        crate::metrics::record_capture_payment_total(result.is_ok());
        result.map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn verify_razorpay_payment(
        context: &Context,
        input: VerifyRazorpayPaymentInput,
    ) -> FieldResult<VerifyRazorpayPaymentResult> {
        if !context.is_admin() {
            query_root::ensure_customer_can_access_order(context, &input.order_id).await?;
        }
        info!(
            request_id = ?context.request_id(),
            client_action = ?context.client_action(),
            auth_mode = %context.auth_mode(),
            order_id = %input.order_id,
            has_idempotency_key = context.idempotency_key().is_some(),
            "checkout.verify_razorpay_payment.start"
        );
        let request_id = context.request_id().map(|s| s.to_string());
        let result = crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "verify_razorpay_payment",
            context.idempotency_key(),
            || async move {
                payment_intents::handlers::verify_razorpay_payment(input, request_id.as_deref())
                    .await
            },
        )
        .await;
        if let Err(ref e) = result {
            warn!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                auth_mode = %context.auth_mode(),
                has_idempotency_key = context.idempotency_key().is_some(),
                error = %e,
                "checkout.verify_razorpay_payment.failed"
            );
        } else {
            info!(
                request_id = ?context.request_id(),
                client_action = ?context.client_action(),
                auth_mode = %context.auth_mode(),
                "checkout.verify_razorpay_payment.success"
            );
        }
        result.map_err(|e| e.into_field_error())
    }

    // ProductImage
    #[instrument(skip_all, err(Debug))]
    async fn delete_product_image(
        context: &Context,
        image_id: String,
    ) -> FieldResult<Vec<ProductImage>> {
        require_admin(context)?;
        product_images::handlers::delete_product_image(image_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_product_image(
        context: &Context,
        product_image: ProductImageMutation,
    ) -> FieldResult<Vec<ProductImage>> {
        require_admin(context)?;
        product_images::handlers::update_product_image(product_image)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Shipments
    #[instrument(skip_all, err(Debug))]
    async fn create_shipment(context: &Context, input: NewShipment) -> FieldResult<Vec<Shipment>> {
        require_admin(context)?;
        shipments::handlers::create_shipment(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_shipment(
        context: &Context,
        input: UpdateShipment,
    ) -> FieldResult<Vec<Shipment>> {
        require_admin(context)?;
        shipments::handlers::update_shipment(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Customer: refresh shipment rows from Shiprocket track-by-AWB (configure Shiprocket webhooks for automatic updates).
    #[instrument(skip_all, err(Debug))]
    async fn sync_order_shipments_from_shiprocket(
        context: &Context,
        order_id: String,
    ) -> FieldResult<Vec<Shipment>> {
        query_root::ensure_customer_can_access_order(context, order_id.trim()).await?;
        let oid = parse_i64(order_id.trim(), "order_id").map_err(|e| e.into_field_error())?;
        shipments::handlers::sync_order_shipments_from_shiprocket(oid)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Coupons
    #[instrument(skip_all, err(Debug))]
    async fn apply_coupon(context: &Context, input: ApplyCoupon) -> FieldResult<Vec<Coupon>> {
        let user_id = require_customer_actor(context)?;
        crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "apply_coupon",
            context.idempotency_key(),
            || async move { coupons::handlers::apply_coupon(input, user_id).await },
        )
        .await
        .map_err(|e| e.into_field_error())
    }

    /// Admin: create a coupon.
    #[instrument(skip_all, err(Debug))]
    async fn create_coupon_admin(context: &Context, input: CreateCouponInput) -> FieldResult<bool> {
        require_admin(context)?;
        coupons::handlers::create_coupon_admin(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: update a coupon.
    #[instrument(skip_all, err(Debug))]
    async fn update_coupon_admin(context: &Context, input: UpdateCouponInput) -> FieldResult<bool> {
        require_admin(context)?;
        coupons::handlers::update_coupon_admin(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: delete a coupon.
    #[instrument(skip_all, err(Debug))]
    async fn delete_coupon_admin(
        context: &Context,
        input: DeleteCouponAdminInput,
    ) -> FieldResult<Vec<CouponAdmin>> {
        require_admin(context)?;
        coupons::handlers::delete_coupon_admin(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // User roles
    #[instrument(skip_all, err(Debug))]
    async fn create_user_role(context: &Context, input: NewUserRole) -> FieldResult<Vec<UserRole>> {
        require_admin(context)?;
        user_roles::handlers::create_user_role(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_user_role(
        context: &Context,
        input: SearchUserRoleInput,
    ) -> FieldResult<Vec<UserRole>> {
        require_admin(context)?;
        user_roles::handlers::search_user_role(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_user_role(
        context: &Context,
        input: UserRoleMutation,
    ) -> FieldResult<Vec<UserRole>> {
        require_admin(context)?;
        let updated = user_roles::handlers::update_user_role(input).await;
        admin_roles::forget_all();
        updated.map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_user_role(
        context: &Context,
        input: DeleteUserRoleInput,
    ) -> FieldResult<Vec<UserRole>> {
        require_admin(context)?;
        let deleted = user_roles::handlers::delete_user_role(input).await;
        admin_roles::forget_all();
        deleted.map_err(|e| e.into_field_error())
    }

    // Transactions
    #[instrument(skip_all, err(Debug))]
    async fn create_transaction(
        context: &Context,
        input: NewTransaction,
    ) -> FieldResult<Vec<Transaction>> {
        require_admin(context)?;
        transactions::handlers::create_transaction(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_transaction(
        context: &Context,
        input: SearchTransactionInput,
    ) -> FieldResult<Vec<Transaction>> {
        require_admin(context)?;
        transactions::handlers::search_transaction(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_transaction(
        context: &Context,
        input: TransactionMutation,
    ) -> FieldResult<Vec<Transaction>> {
        require_admin(context)?;
        transactions::handlers::update_transaction(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_transaction(
        context: &Context,
        input: DeleteTransactionInput,
    ) -> FieldResult<Vec<Transaction>> {
        require_admin(context)?;
        transactions::handlers::delete_transaction(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Newsletter subscribers
    #[instrument(skip_all, err(Debug))]
    async fn create_newsletter_subscriber(
        context: &Context,
        input: NewNewsletterSubscriber,
    ) -> FieldResult<Vec<NewsletterSubscriber>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::create_newsletter_subscriber(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_newsletter_subscriber(
        context: &Context,
        input: SearchNewsletterSubscriberInput,
    ) -> FieldResult<Vec<NewsletterSubscriber>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::search_newsletter_subscriber(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_newsletter_subscriber(
        context: &Context,
        input: NewsletterSubscriberMutation,
    ) -> FieldResult<Vec<NewsletterSubscriber>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::update_newsletter_subscriber(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_newsletter_subscriber(
        context: &Context,
        input: DeleteNewsletterSubscriberInput,
    ) -> FieldResult<Vec<NewsletterSubscriber>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::delete_newsletter_subscriber(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Public: storefront footer signup. Deliberately not `require_admin`/`require_jwt`-gated —
    /// unlike every other newsletter mutation above, this one exists specifically for an
    /// anonymous visitor who isn't logged in and has no guest session tied to the address.
    /// A duplicate email surfaces as the DB's existing unique-constraint error
    /// (`AlreadyExists`); the frontend maps that to a friendly "already subscribed" message.
    #[instrument(skip_all, err(Debug))]
    async fn subscribe_newsletter(
        context: &Context,
        email: String,
        website: Option<String>,
    ) -> FieldResult<bool> {
        // A filled honeypot receives a generic success without storing anything.
        if website
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
        {
            return Ok(true);
        }
        let trimmed = email.trim();
        if trimmed.chars().any(char::is_whitespace) || trimmed.matches('@').count() != 1 {
            return Err(juniper::FieldError::new(
                "A valid email address is required",
                juniper::Value::null(),
            ));
        }
        crate::validation::validate_email(trimmed).map_err(|error| error.into_field_error())?;
        crate::newsletter_guard::check_signup(trimmed, context.guest_session_id())
            .map_err(|error| error.into_field_error())?;
        newsletter_subscribers::handlers::create_newsletter_subscriber(NewNewsletterSubscriber {
            email: trimmed.to_string(),
        })
        .await
        .map(|_| true)
        .map_err(|e| e.into_field_error())
    }

    /// Public: the one-click unsubscribe link embedded in every campaign email. Verified by
    /// signed token (see core_operations::handlers::newsletter_subscribers::unsubscribe_token),
    /// not by auth — the whole point is that it works without logging in.
    #[instrument(skip_all, err(Debug))]
    async fn unsubscribe_newsletter(
        _context: &Context,
        input: UnsubscribeNewsletterInput,
    ) -> FieldResult<bool> {
        newsletter_subscribers::handlers::unsubscribe_newsletter(input)
            .await
            .map(|_| true)
            .map_err(|e| e.into_field_error())
    }

    /// Admin: compose and immediately send a campaign to every non-unsubscribed subscriber.
    #[instrument(skip_all, err(Debug))]
    async fn send_newsletter_campaign(
        context: &Context,
        input: SendNewsletterCampaignInput,
    ) -> FieldResult<Vec<NewsletterCampaign>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::send_newsletter_campaign(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: campaign history — omit campaignId to list every campaign ever sent.
    #[instrument(skip_all, err(Debug))]
    async fn search_newsletter_campaign(
        context: &Context,
        input: SearchNewsletterCampaignInput,
    ) -> FieldResult<Vec<NewsletterCampaign>> {
        require_admin(context)?;
        newsletter_subscribers::handlers::search_newsletter_campaign(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Sizes
    #[instrument(skip_all, err(Debug))]
    async fn create_size(context: &Context, input: NewSize) -> FieldResult<Vec<Size>> {
        require_admin(context)?;
        sizes::handlers::create_size(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_size(context: &Context, input: SearchSizeInput) -> FieldResult<Vec<Size>> {
        // Public: unlike its create/update/delete siblings, this is the live storefront's
        // size-selector/reference-data read (fetchSizesWithSession, guest-session, no admin
        // creds) — not just an admin-panel dropdown. Locking it to require_admin() broke the
        // product detail page's size selector and /api/sizes for every signed-out customer.
        let _ = context;
        sizes::handlers::search_size(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_size(context: &Context, input: SizeMutation) -> FieldResult<Vec<Size>> {
        require_admin(context)?;
        sizes::handlers::update_size(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_size(context: &Context, input: DeleteSizeInput) -> FieldResult<Vec<Size>> {
        require_admin(context)?;
        sizes::handlers::delete_size(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Fabrics
    #[instrument(skip_all, err(Debug))]
    async fn create_fabric(context: &Context, input: NewFabric) -> FieldResult<Vec<Fabric>> {
        require_admin(context)?;
        fabrics::handlers::create_fabric(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_fabric(
        context: &Context,
        input: SearchFabricInput,
    ) -> FieldResult<Vec<Fabric>> {
        require_admin(context)?;
        fabrics::handlers::search_fabric(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_fabric(context: &Context, input: FabricMutation) -> FieldResult<Vec<Fabric>> {
        require_admin(context)?;
        fabrics::handlers::update_fabric(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_fabric(
        context: &Context,
        input: DeleteFabricInput,
    ) -> FieldResult<Vec<Fabric>> {
        require_admin(context)?;
        fabrics::handlers::delete_fabric(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Weaves
    #[instrument(skip_all, err(Debug))]
    async fn create_weave(context: &Context, input: NewWeave) -> FieldResult<Vec<Weave>> {
        require_admin(context)?;
        weaves::handlers::create_weave(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_weave(context: &Context, input: SearchWeaveInput) -> FieldResult<Vec<Weave>> {
        require_admin(context)?;
        weaves::handlers::search_weave(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_weave(context: &Context, input: WeaveMutation) -> FieldResult<Vec<Weave>> {
        require_admin(context)?;
        weaves::handlers::update_weave(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_weave(context: &Context, input: DeleteWeaveInput) -> FieldResult<Vec<Weave>> {
        require_admin(context)?;
        weaves::handlers::delete_weave(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Occasions
    #[instrument(skip_all, err(Debug))]
    async fn create_occasion(context: &Context, input: NewOccasion) -> FieldResult<Vec<Occasion>> {
        require_admin(context)?;
        occasions::handlers::create_occasion(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_occasion(
        context: &Context,
        input: SearchOccasionInput,
    ) -> FieldResult<Vec<Occasion>> {
        // Public: unlike its create/update/delete siblings, this is the live storefront's
        // occasion-filter read (fetchOccasionsWithSession, guest-session, no admin creds) — not
        // just an admin-panel dropdown. Locking it to require_admin() broke /api/storefront-filters
        // for every signed-out customer.
        let _ = context;
        occasions::handlers::search_occasion(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_occasion(
        context: &Context,
        input: OccasionMutation,
    ) -> FieldResult<Vec<Occasion>> {
        require_admin(context)?;
        occasions::handlers::update_occasion(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_occasion(
        context: &Context,
        input: DeleteOccasionInput,
    ) -> FieldResult<Vec<Occasion>> {
        require_admin(context)?;
        occasions::handlers::delete_occasion(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Colors
    #[instrument(skip_all, err(Debug))]
    async fn create_color(context: &Context, input: NewColor) -> FieldResult<Vec<Color>> {
        require_admin(context)?;
        colors::handlers::create_color(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_color(context: &Context, input: SearchColorInput) -> FieldResult<Vec<Color>> {
        require_admin(context)?;
        colors::handlers::search_color(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_color(context: &Context, input: ColorMutation) -> FieldResult<Vec<Color>> {
        require_admin(context)?;
        colors::handlers::update_color(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_color(context: &Context, input: DeleteColorInput) -> FieldResult<Vec<Color>> {
        require_admin(context)?;
        colors::handlers::delete_color(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Event logs
    #[instrument(skip_all, err(Debug))]
    async fn create_event_log(context: &Context, input: NewEventLog) -> FieldResult<Vec<EventLog>> {
        require_admin(context)?;
        event_logs::handlers::create_event_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_event_log(
        context: &Context,
        input: SearchEventLogInput,
    ) -> FieldResult<Vec<EventLog>> {
        require_admin(context)?;
        event_logs::handlers::search_event_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_event_log(
        context: &Context,
        input: EventLogMutation,
    ) -> FieldResult<Vec<EventLog>> {
        require_admin(context)?;
        event_logs::handlers::update_event_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_event_log(
        context: &Context,
        input: DeleteEventLogInput,
    ) -> FieldResult<Vec<EventLog>> {
        require_admin(context)?;
        event_logs::handlers::delete_event_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // User activities
    #[instrument(skip_all, err(Debug))]
    async fn create_user_activity(
        context: &Context,
        input: NewUserActivity,
    ) -> FieldResult<Vec<UserActivity>> {
        require_admin(context)?;
        user_activities::handlers::create_user_activity(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_user_activity(
        context: &Context,
        input: SearchUserActivityInput,
    ) -> FieldResult<Vec<UserActivity>> {
        require_admin(context)?;
        user_activities::handlers::search_user_activity(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_user_activity(
        context: &Context,
        input: UserActivityMutation,
    ) -> FieldResult<Vec<UserActivity>> {
        require_admin(context)?;
        user_activities::handlers::update_user_activity(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_user_activity(
        context: &Context,
        input: DeleteUserActivityInput,
    ) -> FieldResult<Vec<UserActivity>> {
        require_admin(context)?;
        user_activities::handlers::delete_user_activity(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Inventory logs
    #[instrument(skip_all, err(Debug))]
    async fn create_inventory_log(
        context: &Context,
        input: NewInventoryLog,
    ) -> FieldResult<Vec<InventoryLog>> {
        require_admin(context)?;
        inventory_logs::handlers::create_inventory_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_inventory_log(
        context: &Context,
        input: InventoryLogMutation,
    ) -> FieldResult<Vec<InventoryLog>> {
        require_admin(context)?;
        inventory_logs::handlers::update_inventory_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_inventory_log(
        context: &Context,
        input: DeleteInventoryLogInput,
    ) -> FieldResult<Vec<InventoryLog>> {
        require_admin(context)?;
        inventory_logs::handlers::delete_inventory_log(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Product mood mappings
    #[instrument(skip_all, err(Debug))]
    async fn create_product_mood_mapping(
        context: &Context,
        input: NewProductMoodMapping,
    ) -> FieldResult<Vec<ProductMoodMapping>> {
        require_admin(context)?;
        product_mood_mappings::handlers::create_product_mood_mapping(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn search_product_mood_mapping(
        context: &Context,
        input: SearchProductMoodMappingInput,
    ) -> FieldResult<Vec<ProductMoodMapping>> {
        require_admin(context)?;
        product_mood_mappings::handlers::search_product_mood_mapping(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_product_mood_mapping(
        context: &Context,
        input: DeleteProductMoodMappingInput,
    ) -> FieldResult<Vec<ProductMoodMapping>> {
        require_admin(context)?;
        product_mood_mappings::handlers::delete_product_mood_mapping(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Refunds
    #[instrument(skip_all, err(Debug))]
    async fn create_refund(context: &Context, input: NewRefund) -> FieldResult<Vec<Refund>> {
        require_admin(context)?;
        refunds::handlers::create_refund(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Resolve NeedsReview manually (paid / cancelled / refunded).
    #[instrument(skip_all, err(Debug))]
    async fn resolve_needs_review(
        context: &Context,
        input: ResolveNeedsReviewInput,
    ) -> FieldResult<bool> {
        require_admin(context)?;
        refunds::handlers::resolve_needs_review(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Resolve a RefundAttempt stuck in needs_review (retry / mark_settled).
    #[instrument(skip_all, err(Debug))]
    async fn resolve_refund_attempt_needs_review(
        context: &Context,
        input: ResolveRefundAttemptNeedsReviewInput,
    ) -> FieldResult<bool> {
        require_admin(context)?;
        refunds::handlers::resolve_refund_attempt_needs_review(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Reviews
    #[instrument(skip_all, err(Debug))]
    async fn create_review(context: &Context, mut input: NewReview) -> FieldResult<Vec<Review>> {
        let uid = require_jwt(context)?.to_string();
        if !context.is_admin() {
            input.user_id = uid;
        }
        reviews::handlers::create_review(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_review(
        context: &Context,
        mut input: ReviewMutation,
    ) -> FieldResult<Vec<Review>> {
        ensure_customer_owns_review(context, &input.review_id).await?;
        if !context.is_admin() {
            input.user_id = None;
            input.product_id = None;
        }
        reviews::handlers::update_review(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_review(context: &Context, review_id: String) -> FieldResult<Vec<Review>> {
        require_admin(context)?;
        reviews::handlers::delete_review(review_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin review moderation: approve/reject a review.
    #[instrument(skip_all, err(Debug))]
    async fn admin_update_review_status(
        context: &Context,
        input: crate::resolvers::reviews::schema::AdminUpdateReviewStatusInput,
    ) -> FieldResult<bool> {
        require_admin(context)?;
        reviews::handlers::admin_update_review_status(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Inventory
    #[instrument(skip_all, err(Debug))]
    async fn create_inventory_item(
        context: &Context,
        input: NewInventoryItem,
    ) -> FieldResult<Vec<InventoryItem>> {
        require_admin(context)?;
        inventory::handlers::create_inventory_item(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_inventory_item(
        context: &Context,
        input: InventoryItemMutation,
    ) -> FieldResult<Vec<InventoryItem>> {
        require_admin(context)?;
        inventory::handlers::update_inventory_item(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_inventory_item(
        context: &Context,
        inventory_id: String,
    ) -> FieldResult<Vec<InventoryItem>> {
        require_admin(context)?;
        inventory::handlers::delete_inventory_item(inventory_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Product variants
    #[instrument(skip_all, err(Debug))]
    async fn create_product_variant(
        context: &Context,
        input: NewProductVariant,
    ) -> FieldResult<Vec<ProductVariant>> {
        require_admin(context)?;
        product_variants::handlers::create_product_variant(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_product_variant(
        context: &Context,
        input: ProductVariantMutation,
    ) -> FieldResult<Vec<ProductVariant>> {
        require_admin(context)?;
        product_variants::handlers::update_product_variant(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_product_variant(
        context: &Context,
        input: DeleteProductVariantInput,
    ) -> FieldResult<Vec<ProductVariant>> {
        require_admin(context)?;
        product_variants::handlers::delete_product_variant(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Product moods
    #[instrument(skip_all, err(Debug))]
    async fn create_product_mood(
        context: &Context,
        input: NewProductMood,
    ) -> FieldResult<Vec<ProductMood>> {
        require_admin(context)?;
        product_moods::handlers::create_product_mood(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_product_mood(
        context: &Context,
        input: ProductMoodMutation,
    ) -> FieldResult<Vec<ProductMood>> {
        require_admin(context)?;
        product_moods::handlers::update_product_mood(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_product_mood(
        context: &Context,
        input: DeleteProductMoodInput,
    ) -> FieldResult<Vec<ProductMood>> {
        require_admin(context)?;
        product_moods::handlers::delete_product_mood(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Shipping methods
    #[instrument(skip_all, err(Debug))]
    async fn create_shipping_method(
        context: &Context,
        input: NewShippingMethod,
    ) -> FieldResult<Vec<ShippingMethod>> {
        require_admin(context)?;
        shipping_methods::handlers::create_shipping_method(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_shipping_method(
        context: &Context,
        input: ShippingMethodMutation,
    ) -> FieldResult<Vec<ShippingMethod>> {
        require_admin(context)?;
        shipping_methods::handlers::update_shipping_method(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_shipping_method(
        context: &Context,
        method_id: String,
    ) -> FieldResult<Vec<ShippingMethod>> {
        require_admin(context)?;
        shipping_methods::handlers::delete_shipping_method(method_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    /// Admin: update the abandoned-cart worker's schedule. Only the fields provided are
    /// changed; the worker picks up the new values on its next poll, no restart needed.
    #[instrument(skip_all, err(Debug))]
    async fn update_abandoned_cart_settings(
        context: &Context,
        input: UpdateAbandonedCartSettingsInput,
    ) -> FieldResult<AbandonedCartSettings> {
        require_admin(context)?;
        app_settings::handlers::update_abandoned_cart_settings(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    async fn update_business_settings(
        context: &Context,
        settings_json: String,
    ) -> FieldResult<String> {
        require_admin(context)?;
        app_settings::handlers::update_business_settings(settings_json)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Shipping addresses
    #[instrument(skip_all, err(Debug))]
    async fn create_shipping_address(
        context: &Context,
        mut input: NewShippingAddress,
    ) -> FieldResult<Vec<ShippingAddress>> {
        let jwt_uid = require_jwt(context)?.to_string();
        if !context.is_admin() {
            input.user_id = Some(jwt_uid);
        }
        crate::idempotency::with_idempotency(
            context.redis_url.as_deref(),
            "create_shipping_address",
            context.idempotency_key(),
            || async move { shipping_addresses::handlers::create_shipping_address(input).await },
        )
        .await
        .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn update_shipping_address(
        context: &Context,
        mut input: ShippingAddressMutation,
    ) -> FieldResult<Vec<ShippingAddress>> {
        let jwt_uid = require_jwt(context)?.to_string();
        ensure_customer_owns_shipping_address(context, &input.shipping_address_id).await?;
        if !context.is_admin() {
            input.user_id = Some(jwt_uid);
        }
        shipping_addresses::handlers::update_shipping_address(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    #[instrument(skip_all, err(Debug))]
    async fn delete_shipping_address(
        context: &Context,
        shipping_address_id: String,
    ) -> FieldResult<Vec<ShippingAddress>> {
        let _ = require_jwt(context)?;
        ensure_customer_owns_shipping_address(context, &shipping_address_id).await?;
        shipping_addresses::handlers::delete_shipping_address(shipping_address_id)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Order Events
    #[instrument(skip_all, err(Debug))]
    async fn create_order_event(
        context: &Context,
        input: NewOrderEvent,
    ) -> FieldResult<Vec<OrderEvent>> {
        require_admin_or_internal_service(context)?;
        order_events::handlers::create_order_event(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Product Images — R2 confirm upload
    #[instrument(skip_all, err(Debug))]
    async fn confirm_image_upload(
        context: &Context,
        input: ConfirmImageUpload,
    ) -> FieldResult<Vec<ProductImage>> {
        require_admin(context)?;
        product_images::handlers::confirm_image_upload(input)
            .await
            .map_err(|e| e.into_field_error())
    }

    // Product Images — sync order (update kept, bulk insert new, delete removed)
    #[instrument(skip_all, err(Debug))]
    async fn sync_product_images(
        context: &Context,
        input: SyncProductImagesInput,
    ) -> FieldResult<Vec<ProductImage>> {
        require_admin(context)?;
        product_images::handlers::sync_product_images(input)
            .await
            .map_err(|e| e.into_field_error())
    }
}
