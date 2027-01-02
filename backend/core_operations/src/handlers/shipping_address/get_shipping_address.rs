use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::shipping_addresses;
use proto::proto::core::{
    GetShippingAddressRequest, ShippingAddressResponse, ShippingAddressesResponse,
};
use sea_orm::{ColumnTrait, ConnectionTrait, DatabaseTransaction, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};

/// The address a customer is checking out to. It must be theirs and still be in their list.
pub async fn checkout_address(
    conn: &impl ConnectionTrait,
    address_id: i64,
    user_id: i64,
) -> Result<shipping_addresses::Model, Status> {
    let address = shipping_addresses::Entity::find_by_id(address_id)
        .filter(shipping_addresses::Column::IsDeleted.eq(0))
        .one(conn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| {
            Status::invalid_argument(
                "This address was changed or removed. Reload the page and choose your address again.",
            )
        })?;
    if address.user_id != Some(user_id) {
        return Err(Status::permission_denied(
            "Shipping address does not belong to the requesting user",
        ));
    }
    Ok(address)
}

pub async fn get_shipping_address(
    txn: &DatabaseTransaction,
    _request: Request<GetShippingAddressRequest>,
) -> Result<Response<ShippingAddressesResponse>, Status> {
    match shipping_addresses::Entity::find()
        .filter(shipping_addresses::Column::IsDeleted.eq(0))
        .all(txn)
        .await
    {
        Ok(models) => {
            let items = models
                .into_iter()
                .map(|m| ShippingAddressResponse {
                    shipping_address_id: m.shipping_address_id,
                    user_id: m.user_id,
                    is_default: m.is_default == 1,
                    country: m.country,
                    state_region: m.state_region,
                    city: m.city,
                    postal_code: m.postal_code,
                    road: m.road,
                    apartment_no_or_name: m.apartment_no_or_name,
                    recipient_name: m.recipient_name,
                    phone_number: m.phone_number,
                })
                .collect();
            Ok(Response::new(ShippingAddressesResponse { items }))
        }
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
