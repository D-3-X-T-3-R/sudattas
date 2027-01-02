use proto::proto::core::{
    AbandonedCartSettingsResponse, GetAbandonedCartSettingsRequest,
    UpdateAbandonedCartSettingsRequest,
};
use tracing::instrument;

use super::schema::{AbandonedCartSettings, UpdateAbandonedCartSettingsInput};
use crate::resolvers::{
    error::GqlError,
    utils::{connect_grpc_client, parse_i64},
};

pub(crate) async fn business_settings() -> Result<String, GqlError> {
    let mut client = connect_grpc_client().await?;
    Ok(client
        .get_business_settings(proto::proto::core::GetBusinessSettingsRequest {})
        .await?
        .into_inner()
        .settings_json)
}

pub(crate) async fn update_business_settings(settings_json: String) -> Result<String, GqlError> {
    let mut client = connect_grpc_client().await?;
    Ok(client
        .update_business_settings(proto::proto::core::UpdateBusinessSettingsRequest {
            settings_json,
        })
        .await?
        .into_inner()
        .settings_json)
}

pub(crate) async fn storefront_settings() -> Result<super::schema::StorefrontSettings, GqlError> {
    let json = business_settings().await?;
    let settings: serde_json::Value = serde_json::from_str(&json).map_err(|_| {
        GqlError::new(
            "Invalid saved business settings",
            crate::resolvers::error::Code::Internal,
        )
    })?;
    let integer = |key: &str| {
        settings
            .get(key)
            .and_then(|v| v.as_i64())
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| {
                GqlError::new(
                    "Invalid public business settings",
                    crate::resolvers::error::Code::Internal,
                )
            })
    };
    Ok(super::schema::StorefrontSettings {
        cancel_window_hours: integer("cancelWindowHours")?,
        return_window_days: integer("returnWindowDays")?,
        pickup_delay_hours: integer("pickupDelayHours")?,
        free_shipping_threshold_minor: integer("freeShippingThresholdMinor")?,
        store_display_name: settings
            .get("storeDisplayName")
            .and_then(|v| v.as_str())
            .unwrap_or("Sudatta's")
            .to_string(),
    })
}

fn settings_response_to_gql(row: AbandonedCartSettingsResponse) -> AbandonedCartSettings {
    AbandonedCartSettings {
        enabled: row.enabled,
        delay_hours: row.delay_hours.to_string(),
        poll_interval_sec: row.poll_interval_sec.to_string(),
    }
}

#[instrument(skip_all)]
pub(crate) async fn abandoned_cart_settings() -> Result<AbandonedCartSettings, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .get_abandoned_cart_settings(GetAbandonedCartSettingsRequest {})
        .await?;
    Ok(settings_response_to_gql(response.into_inner()))
}

#[instrument(skip_all)]
pub(crate) async fn update_abandoned_cart_settings(
    input: UpdateAbandonedCartSettingsInput,
) -> Result<AbandonedCartSettings, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .update_abandoned_cart_settings(UpdateAbandonedCartSettingsRequest {
            enabled: input.enabled,
            delay_hours: input
                .delay_hours
                .as_deref()
                .map(|v| parse_i64(v, "delay_hours"))
                .transpose()?,
            poll_interval_sec: input
                .poll_interval_sec
                .as_deref()
                .map(|v| parse_i64(v, "poll_interval_sec"))
                .transpose()?,
        })
        .await?;
    Ok(settings_response_to_gql(response.into_inner()))
}
