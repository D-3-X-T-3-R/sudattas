//! Runtime business configuration. The database is authoritative after initialization;
//! old environment values are used only to bootstrap a previously unconfigured database.
use crate::handlers::db_errors::map_db_error_to_status;
use chrono::Utc;
use core_db_entities::entity::app_settings;
use sea_orm::{ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};
use serde::{Deserialize, Serialize};
use std::sync::{OnceLock, RwLock};
use tonic::Status;

pub const SETTINGS_KEY: &str = "business.settings";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BusinessSettings {
    pub cancel_window_hours: i64,
    /// Settings saved before this field existed must still load.
    #[serde(default = "default_unpaid_order_hold_minutes")]
    pub unpaid_order_hold_minutes: i64,
    pub return_window_days: i64,
    pub pickup_delay_hours: i64,
    pub free_shipping_threshold_minor: i64,
    pub pickup_location: String,
    pub pickup_postcode: String,
    pub default_weight_kg: f64,
    pub package_length_cm: f64,
    pub package_breadth_cm: f64,
    pub package_height_cm: f64,
    pub courier_id: Option<i64>,
    pub notification_emails: Vec<String>,
    pub store_display_name: String,
}

fn default_unpaid_order_hold_minutes() -> i64 {
    30
}

impl Default for BusinessSettings {
    fn default() -> Self {
        Self {
            cancel_window_hours: 12,
            unpaid_order_hold_minutes: default_unpaid_order_hold_minutes(),
            return_window_days: 7,
            pickup_delay_hours: 48,
            free_shipping_threshold_minor: 1_500_000,
            pickup_location: "Primary".into(),
            pickup_postcode: String::new(),
            default_weight_kg: 0.7,
            package_length_cm: 10.0,
            package_breadth_cm: 10.0,
            package_height_cm: 10.0,
            courier_id: None,
            notification_emails: vec![],
            store_display_name: "Sudatta's Designer Boutique".into(),
        }
    }
}

impl BusinessSettings {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=8760).contains(&self.cancel_window_hours) {
            return Err("Cancellation window must be 1–8760 hours");
        }
        if !(5..=1440).contains(&self.unpaid_order_hold_minutes) {
            return Err("Unpaid order hold must be 5–1440 minutes");
        }
        if !(1..=365).contains(&self.return_window_days) {
            return Err("Return window must be 1–365 days");
        }
        if self.pickup_delay_hours < self.cancel_window_hours || self.pickup_delay_hours > 8760 {
            return Err(
                "Pickup delay must be at least the cancellation window and no more than 8760 hours",
            );
        }
        if !(0..=i64::from(i32::MAX)).contains(&self.free_shipping_threshold_minor) {
            return Err("Free-shipping threshold is outside the supported range");
        }
        if self.pickup_location.trim().is_empty() || self.pickup_location.len() > 100 {
            return Err("Pickup location must contain 1–100 characters");
        }
        if !self.pickup_postcode.is_empty()
            && (self.pickup_postcode.len() != 6
                || !self.pickup_postcode.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err("Pickup postcode must contain six digits");
        }
        if !self.default_weight_kg.is_finite() || !(0.05..=1000.0).contains(&self.default_weight_kg)
        {
            return Err("Parcel weight must be 0.05–1000 kg");
        }
        for dimension in [
            self.package_length_cm,
            self.package_breadth_cm,
            self.package_height_cm,
        ] {
            if !dimension.is_finite() || !(0.1..=200.0).contains(&dimension) {
                return Err("Package dimensions must be 0.1–200 cm");
            }
        }
        if self.courier_id.is_some_and(|id| id <= 0) {
            return Err("Courier ID must be positive, or blank for automatic selection");
        }
        if self.store_display_name.trim().is_empty()
            || self.store_display_name.len() > 160
            || self.store_display_name.chars().any(char::is_control)
        {
            return Err("Store display name must contain 1–160 printable characters");
        }
        if self.notification_emails.len() > 20
            || self.notification_emails.iter().any(|email| {
                email.len() > 254
                    || email.chars().any(char::is_whitespace)
                    || email.chars().any(char::is_control)
                    || !email.split_once('@').is_some_and(|(user, domain)| {
                        !user.is_empty() && domain.contains('.') && !domain.contains('@')
                    })
            })
        {
            return Err("Enter up to 20 valid notification email addresses");
        }
        Ok(())
    }
}

static CACHE: OnceLock<RwLock<Option<BusinessSettings>>> = OnceLock::new();

pub fn publish(settings: BusinessSettings) {
    *CACHE
        .get_or_init(|| RwLock::new(None))
        .write()
        .unwrap_or_else(|e| e.into_inner()) = Some(settings);
}

pub fn current() -> BusinessSettings {
    CACHE
        .get_or_init(|| RwLock::new(None))
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(legacy_defaults)
}

/// Compatibility for a first rollout and isolated legacy test harnesses. Once a DB
/// settings row is loaded, environment values no longer participate in live decisions.
fn legacy_defaults() -> BusinessSettings {
    let mut settings = BusinessSettings::default();
    let integer = |key: &str, default: i64| {
        std::env::var(key)
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .unwrap_or(default)
    };
    settings.cancel_window_hours = integer("CANCEL_WINDOW_HOURS", settings.cancel_window_hours);
    settings.unpaid_order_hold_minutes = integer(
        "UNPAID_ORDER_HOLD_MINUTES",
        settings.unpaid_order_hold_minutes,
    );
    settings.return_window_days = integer("RETURN_WINDOW_DAYS", settings.return_window_days);
    settings.pickup_delay_hours = integer("PICKUP_DELAY_HOURS", settings.pickup_delay_hours);
    settings.free_shipping_threshold_minor = std::env::var("FREE_SHIPPING_THRESHOLD_MINOR")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|v| *v >= 0)
        .unwrap_or(settings.free_shipping_threshold_minor);
    let string = |key: &str, default: String| {
        std::env::var(key)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(default)
            .trim()
            .to_string()
    };
    settings.pickup_location = string("SHIPROCKET_PICKUP_LOCATION", settings.pickup_location);
    settings.pickup_postcode = string("SHIPROCKET_PICKUP_POSTCODE", settings.pickup_postcode);
    settings.store_display_name = string("STORE_DISPLAY_NAME", settings.store_display_name);
    let number = |key: &str, default: f64| {
        std::env::var(key)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    settings.default_weight_kg = number("SHIPROCKET_DEFAULT_WEIGHT_KG", settings.default_weight_kg);
    settings.package_length_cm = number("SHIPROCKET_PACKAGE_LENGTH_CM", settings.package_length_cm);
    settings.package_breadth_cm =
        number("SHIPROCKET_PACKAGE_BREADTH_CM", settings.package_breadth_cm);
    settings.package_height_cm = number("SHIPROCKET_PACKAGE_HEIGHT_CM", settings.package_height_cm);
    settings.courier_id = std::env::var("SHIPROCKET_COURIER_ID")
        .ok()
        .and_then(|v| v.parse().ok());
    settings.notification_emails = std::env::var("ADMIN_NOTIFY_EMAILS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
        .collect();
    settings
}

pub async fn load<C: ConnectionTrait>(db: &C) -> Result<BusinessSettings, Status> {
    let row = app_settings::Entity::find_by_id(SETTINGS_KEY)
        .one(db)
        .await
        .map_err(map_db_error_to_status)?;
    let settings: BusinessSettings = match row {
        Some(row) => serde_json::from_str(&row.setting_value)
            .map_err(|_| Status::failed_precondition("Saved business settings are invalid"))?,
        None => legacy_defaults(),
    };
    settings.validate().map_err(Status::invalid_argument)?;
    Ok(settings)
}

pub async fn save<C: ConnectionTrait>(db: &C, json: &str) -> Result<BusinessSettings, Status> {
    let mut settings: BusinessSettings = serde_json::from_str(json)
        .map_err(|_| Status::invalid_argument("Invalid business settings payload"))?;
    settings.pickup_location = settings.pickup_location.trim().to_string();
    settings.pickup_postcode = settings.pickup_postcode.trim().to_string();
    settings.store_display_name = settings.store_display_name.trim().to_string();
    settings.notification_emails = settings
        .notification_emails
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    settings.validate().map_err(Status::invalid_argument)?;
    let value = serde_json::to_string(&settings)
        .map_err(|_| Status::internal("Could not serialize settings"))?;
    app_settings::Entity::insert(app_settings::ActiveModel {
        setting_key: Set(SETTINGS_KEY.into()),
        setting_value: Set(value),
        updated_at: Set(Utc::now()),
    })
    .on_conflict(
        sea_orm::sea_query::OnConflict::column(app_settings::Column::SettingKey)
            .update_columns([
                app_settings::Column::SettingValue,
                app_settings::Column::UpdatedAt,
            ])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await
    .map_err(map_db_error_to_status)?;
    Ok(settings)
}

pub async fn initialize<C: ConnectionTrait>(db: &C) -> Result<(), Status> {
    let settings = load(db).await?;
    let exists = app_settings::Entity::find()
        .filter(app_settings::Column::SettingKey.eq(SETTINGS_KEY))
        .one(db)
        .await
        .map_err(map_db_error_to_status)?
        .is_some();
    if !exists {
        let value = serde_json::to_string(&settings)
            .map_err(|_| Status::internal("Could not serialize settings"))?;
        app_settings::Entity::insert(app_settings::ActiveModel {
            setting_key: Set(SETTINGS_KEY.into()),
            setting_value: Set(value),
            updated_at: Set(Utc::now()),
        })
        .on_conflict(
            sea_orm::sea_query::OnConflict::column(app_settings::Column::SettingKey)
                // Plain `do_nothing()` builds SQL that MySQL rejects.
                .do_nothing_on([app_settings::Column::SettingKey])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await
        .map_err(map_db_error_to_status)?;
    }
    publish(load(db).await?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{DbBackend, MockDatabase, MockExecResult};
    #[test]
    fn defaults_start_without_legacy_business_environment() {
        BusinessSettings::default().validate().unwrap();
    }
    #[test]
    fn rejects_invalid_business_rules() {
        let mut settings = BusinessSettings {
            pickup_delay_hours: 1,
            ..BusinessSettings::default()
        };
        assert!(settings.validate().is_err());
        settings.pickup_delay_hours = 48;
        settings.notification_emails = vec!["bad\naddress".into()];
        assert!(settings.validate().is_err());
        settings.notification_emails.clear();
        settings.free_shipping_threshold_minor = 0;
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn unpaid_order_hold_must_be_five_minutes_to_one_day() {
        for (minutes, valid) in [
            (0, false),
            (4, false),
            (5, true),
            (1440, true),
            (1441, false),
        ] {
            let settings = BusinessSettings {
                unpaid_order_hold_minutes: minutes,
                ..BusinessSettings::default()
            };
            assert_eq!(settings.validate().is_ok(), valid, "{minutes} minutes");
        }
    }

    #[tokio::test]
    async fn settings_saved_before_the_unpaid_order_hold_still_load() {
        let mut saved = serde_json::to_value(BusinessSettings {
            cancel_window_hours: 24,
            ..BusinessSettings::default()
        })
        .unwrap();
        saved
            .as_object_mut()
            .unwrap()
            .remove("unpaidOrderHoldMinutes")
            .expect("field is saved in camelCase");
        let db = MockDatabase::new(DbBackend::MySql)
            .append_query_results([vec![app_settings::Model {
                setting_key: SETTINGS_KEY.into(),
                setting_value: saved.to_string(),
                updated_at: Utc::now(),
            }]])
            .into_connection();
        let settings = load(&db).await.unwrap();
        assert_eq!(settings.unpaid_order_hold_minutes, 30);
        assert_eq!(settings.cancel_window_hours, 24);
    }

    #[tokio::test]
    async fn reads_the_complete_saved_document_and_rejects_corruption() {
        let settings = BusinessSettings {
            cancel_window_hours: 24,
            notification_emails: vec!["saved@example.com".into()],
            ..BusinessSettings::default()
        };
        let row = app_settings::Model {
            setting_key: SETTINGS_KEY.into(),
            setting_value: serde_json::to_string(&settings).unwrap(),
            updated_at: Utc::now(),
        };
        let db = MockDatabase::new(DbBackend::MySql)
            .append_query_results([
                vec![row.clone()],
                vec![app_settings::Model {
                    setting_value: "{}".into(),
                    ..row
                }],
            ])
            .into_connection();
        assert_eq!(load(&db).await.unwrap(), settings);
        assert_eq!(
            load(&db).await.unwrap_err().code(),
            tonic::Code::FailedPrecondition
        );
    }

    #[tokio::test]
    async fn invalid_save_does_not_write_and_valid_save_is_one_statement() {
        let db = MockDatabase::new(DbBackend::MySql)
            .append_exec_results([MockExecResult {
                last_insert_id: 0,
                rows_affected: 1,
            }])
            .into_connection();
        let mut settings = BusinessSettings {
            pickup_delay_hours: 1,
            ..BusinessSettings::default()
        };
        assert_eq!(
            save(&db, &serde_json::to_string(&settings).unwrap())
                .await
                .unwrap_err()
                .code(),
            tonic::Code::InvalidArgument
        );
        settings.pickup_delay_hours = 48;
        settings.store_display_name = " Saved store ".into();
        assert_eq!(
            save(&db, &serde_json::to_string(&settings).unwrap())
                .await
                .unwrap()
                .store_display_name,
            "Saved store"
        );
        assert_eq!(db.into_transaction_log().len(), 1);
    }
}
