use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::shipping_addresses;
use proto::proto::core::{
    ShippingAddressResponse, ShippingAddressesResponse, UpdateShippingAddressRequest,
};
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, DatabaseTransaction, EntityTrait, QueryFilter,
    QuerySelect,
};
use tonic::{Request, Response, Status};

/// Whether the form still describes the saved address. Empty and missing lines are the same.
fn same_address(saved: &shipping_addresses::Model, req: &UpdateShippingAddressRequest) -> bool {
    fn line(text: &Option<String>) -> &str {
        text.as_deref().unwrap_or_default().trim()
    }
    saved.country.trim() == req.country.trim()
        && saved.state_region.trim() == req.state_region.trim()
        && saved.city.trim() == req.city.trim()
        && saved.postal_code.trim() == req.postal_code.trim()
        && line(&saved.road) == line(&req.road)
        && line(&saved.apartment_no_or_name) == line(&req.apartment_no_or_name)
        && line(&saved.recipient_name) == line(&req.recipient_name)
        && line(&saved.phone_number) == line(&req.phone_number)
}

/// Orders point at the address row they were placed with, and booking, emails and invoices read
/// it. So an edit never changes that row: it saves a new one and retires the old one, the same way
/// as deleting. Only the default flag is changed in place.
pub async fn update_shipping_address(
    txn: &DatabaseTransaction,
    request: Request<UpdateShippingAddressRequest>,
) -> Result<Response<ShippingAddressesResponse>, Status> {
    let req = request.into_inner();
    let mut final_is_default = req.is_default;

    // Locked, so that two edits at once cannot both replace it.
    let saved = shipping_addresses::Entity::find_by_id(req.shipping_address_id)
        .filter(shipping_addresses::Column::IsDeleted.eq(0))
        .lock_exclusive()
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| {
            Status::not_found("This address was changed or removed. Reload the page and try again.")
        })?;

    if let Some(user_id) = req.user_id {
        if req.is_default {
            shipping_addresses::Entity::update_many()
                .col_expr(shipping_addresses::Column::IsDefault, Expr::value(0))
                .filter(shipping_addresses::Column::UserId.eq(user_id))
                .exec(txn)
                .await
                .map_err(map_db_error_to_status)?;
        } else {
            let has_other_default = shipping_addresses::Entity::find()
                .filter(shipping_addresses::Column::UserId.eq(user_id))
                .filter(shipping_addresses::Column::ShippingAddressId.ne(req.shipping_address_id))
                .filter(shipping_addresses::Column::IsDefault.eq(1))
                .filter(shipping_addresses::Column::IsDeleted.eq(0))
                .one(txn)
                .await
                .map_err(map_db_error_to_status)?
                .is_some();
            if !has_other_default {
                final_is_default = true;
                shipping_addresses::Entity::update_many()
                    .col_expr(shipping_addresses::Column::IsDefault, Expr::value(0))
                    .filter(shipping_addresses::Column::UserId.eq(user_id))
                    .exec(txn)
                    .await
                    .map_err(map_db_error_to_status)?;
            }
        }
    }

    let is_default_value = if final_is_default { 1 } else { 0 };
    if same_address(&saved, &req) {
        let mut kept: shipping_addresses::ActiveModel = saved.into();
        kept.user_id = ActiveValue::Set(req.user_id);
        kept.is_default = ActiveValue::Set(is_default_value);
        let kept = kept.update(txn).await.map_err(map_db_error_to_status)?;
        return Ok(Response::new(ShippingAddressesResponse {
            items: vec![response(kept)],
        }));
    }

    let mut retired: shipping_addresses::ActiveModel = saved.into();
    retired.is_deleted = ActiveValue::Set(1);
    retired.is_default = ActiveValue::Set(0);
    retired.update(txn).await.map_err(map_db_error_to_status)?;

    let edited = shipping_addresses::ActiveModel {
        shipping_address_id: ActiveValue::NotSet,
        user_id: ActiveValue::Set(req.user_id),
        is_default: ActiveValue::Set(is_default_value),
        country: ActiveValue::Set(req.country),
        state_region: ActiveValue::Set(req.state_region),
        city: ActiveValue::Set(req.city),
        postal_code: ActiveValue::Set(req.postal_code),
        road: ActiveValue::Set(req.road),
        apartment_no_or_name: ActiveValue::Set(req.apartment_no_or_name),
        recipient_name: ActiveValue::Set(req.recipient_name),
        phone_number: ActiveValue::Set(req.phone_number),
        is_deleted: ActiveValue::Set(0),
    }
    .insert(txn)
    .await
    .map_err(map_db_error_to_status)?;
    Ok(Response::new(ShippingAddressesResponse {
        items: vec![response(edited)],
    }))
}

fn response(row: shipping_addresses::Model) -> ShippingAddressResponse {
    ShippingAddressResponse {
        shipping_address_id: row.shipping_address_id,
        user_id: row.user_id,
        is_default: row.is_default == 1,
        country: row.country,
        state_region: row.state_region,
        city: row.city,
        postal_code: row.postal_code,
        road: row.road,
        apartment_no_or_name: row.apartment_no_or_name,
        recipient_name: row.recipient_name,
        phone_number: row.phone_number,
    }
}
