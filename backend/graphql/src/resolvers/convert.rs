//! Shared conversion from gRPC (proto) response types to GraphQL schema types.
//! Money is always in paise (int64); no floats in commerce paths.

use proto::proto::core::{
    CartItemResponse, CategoryResponse, OrderDetailResponse, OrderResponse, ProductImageResponse,
    ProductResponse, WishlistItemResponse,
};

use crate::resolvers::{
    cart::schema::Cart, category::schema::Category, money::money_from_paise,
    order_details::schema::OrderDetails, orders::schema::Order, product::schema::Product,
    product_images::schema::ProductImage, wishlist::schema::WishlistItem,
};

pub fn product_response_to_gql(p: ProductResponse) -> Product {
    let money = money_from_paise(p.price_paise, Some("INR"));
    Product {
        product_id: p.product_id.to_string(),
        name: p.name,
        description: p.description,
        amount_paise: p.price_paise,
        formatted: money.formatted,
        stock_quantity: None,
        category_id: Some(p.category_id.to_string()),
        sku: p.sku,
        slug: p.slug,
        fabric: p.fabric,
        weave: p.weave,
        occasion: p.occasion,
        has_blouse_piece: p.has_blouse_piece,
        care_instructions: p.care_instructions,
        product_status_id: p.product_status_id.map(|v| v.to_string()),
        meta_title: p.meta_title,
        meta_description: p.meta_description,
        max_per_order: p.max_per_order.and_then(|max| i32::try_from(max).ok()),
    }
}

pub fn order_response_to_gql(o: OrderResponse) -> Order {
    let money = money_from_paise(o.total_amount_paise, Some("INR"));
    Order {
        order_id: o.order_id.to_string(),
        user_id: o.user_id.to_string(),
        order_date: o.order_date,
        shipping_address_id: o.shipping_address_id.to_string(),
        total_amount_paise: o.total_amount_paise,
        total_amount_formatted: money.formatted,
        status_id: o.status_id.to_string(),
        public_order_ref: o.public_order_ref,
        refund_settlement_status: o.refund_settlement_status,
        payment_method: o.payment_method,
        cancel_window_ends_at: o.cancel_window_ends_at,
        earliest_booking_at: o.earliest_booking_at,
        pickup_target_at: o.pickup_target_at,
        fulfillment_status: o.fulfillment_status,
        invoice_id: o.invoice_id.map(|v| v.to_string()),
        invoice_number: o.invoice_number,
        invoice_generated_at: o.invoice_generated_at,
        invoice_available: o.invoice_available.unwrap_or(false),
    }
}

pub fn cart_item_response_to_gql(c: CartItemResponse) -> Cart {
    Cart {
        cart_id: c.cart_id.to_string(),
        user_id: c.user_id.to_string(),
        variant_id: c.variant_id.to_string(),
        quantity: c.quantity.to_string(),
        unavailable: c.unavailable,
    }
}

pub fn category_response_to_gql(c: CategoryResponse) -> Category {
    Category {
        category_id: c.category_id.to_string(),
        name: c.name,
        exchange_eligible: c.exchange_eligible,
    }
}

pub fn product_image_response_to_gql(p: ProductImageResponse) -> ProductImage {
    ProductImage {
        image_id: p.image_id.to_string(),
        product_id: p.product_id.to_string(),
        image_base64: p.image_base64,
        alt_text: p.alt_text,
        url: p.url,
        cdn_path: p.cdn_path,
        thumbnail_url: p.thumbnail_url,
    }
}

pub fn order_detail_response_to_gql(o: OrderDetailResponse) -> OrderDetails {
    let money = money_from_paise(o.price_paise, Some("INR"));
    OrderDetails {
        order_detail_id: o.order_detail_id.to_string(),
        order_id: o.order_id.to_string(),
        variant_id: o.variant_id.to_string(),
        quantity: o.quantity.to_string(),
        price_paise: o.price_paise,
        line_total_minor: o.line_total_minor,
        price_formatted: money.formatted,
        item_status: o.item_status,
        cancelled_at: o.cancelled_at,
    }
}

pub fn wishlist_item_response_to_gql(w: WishlistItemResponse) -> WishlistItem {
    WishlistItem {
        wishlist_id: w.wishlist_id.to_string(),
        user_id: w.user_id.to_string(),
        product_id: w.product_id.to_string(),
        date_added: w.date_added,
    }
}
