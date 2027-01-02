use super::user_status::{fetch_status_code_map, resolve_status_code};
use super::{gender_to_string, parse_date_of_birth, parse_gender};
use crate::auth;
use crate::handlers::db_errors::{map_auth_error_to_status, map_db_error_to_status};
use core_db_entities::entity::sea_orm_active_enums::AuthProvider;
use core_db_entities::entity::users;
use proto::proto::core::{UpdateUserRequest, UserResponse, UsersResponse};
use sea_orm::sea_query::LockType;
use sea_orm::{
    ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait, IntoActiveModel, QuerySelect,
};
use tonic::{Request, Response, Status};

/// Saves only the fields that were sent. The others may have been changed by somebody else in the
/// meantime, such as an admin suspending the account.
pub async fn update_user(
    txn: &DatabaseTransaction,
    request: Request<UpdateUserRequest>,
) -> Result<Response<UsersResponse>, Status> {
    let req = request.into_inner();

    let existing = users::Entity::find_by_id(req.user_id)
        .lock(LockType::Update)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found(format!("User with ID {} not found", req.user_id)))?;

    let mut model = existing.clone().into_active_model();

    let auth_provider_str = match &existing.auth_provider {
        AuthProvider::Email => {
            if let Some(plain) = req.password_plain.filter(|p| !p.trim().is_empty()) {
                let hash = auth::hash_password(&plain).map_err(map_auth_error_to_status)?;
                model.password_hash = ActiveValue::Set(Some(hash));
            }
            "email"
        }
        AuthProvider::Google => {
            if req.google_sub.is_some() {
                model.google_sub = ActiveValue::Set(req.google_sub);
            }
            "google"
        }
    };

    if let Some(ref raw) = req.gender {
        model.gender = ActiveValue::Set(Some(parse_gender(raw)?));
    }
    if let Some(ref raw) = req.date_of_birth {
        model.date_of_birth = ActiveValue::Set(Some(parse_date_of_birth(raw)?));
    }

    // Derive full_name from first/last when the caller updates either one and doesn't
    // explicitly override full_name itself; keeps admin views, order emails, and invoices
    // (which all read full_name) in sync with the new first/last name fields.
    if req.full_name.is_some() {
        model.full_name = ActiveValue::Set(req.full_name);
    } else if req.first_name.is_some() || req.last_name.is_some() {
        let first_name = req.first_name.as_ref().or(existing.first_name.as_ref());
        let last_name = req.last_name.as_ref().or(existing.last_name.as_ref());
        let combined = [first_name, last_name]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        let trimmed = combined.trim();
        if !trimmed.is_empty() {
            model.full_name = ActiveValue::Set(Some(trimmed.to_string()));
        }
    }

    if let Some(username) = req.username {
        model.username = ActiveValue::Set(username);
    }
    if let Some(email) = req.email {
        model.email = ActiveValue::Set(email);
    }
    if req.address.is_some() {
        model.address = ActiveValue::Set(req.address);
    }
    if req.phone.is_some() {
        model.phone = ActiveValue::Set(req.phone);
    }
    if req.first_name.is_some() {
        model.first_name = ActiveValue::Set(req.first_name);
    }
    if req.last_name.is_some() {
        model.last_name = ActiveValue::Set(req.last_name);
    }
    if req.role_id.is_some() {
        model.role_id = ActiveValue::Set(req.role_id);
    }

    match model.update(txn).await {
        Ok(updated) => {
            let status_map = fetch_status_code_map(txn).await?;
            Ok(Response::new(UsersResponse {
                items: vec![UserResponse {
                    user_id: updated.user_id,
                    username: updated.username,
                    email: updated.email,
                    auth_provider: auth_provider_str.to_string(),
                    full_name: updated.full_name,
                    address: updated.address,
                    phone: updated.phone,
                    create_date: updated.create_date.to_rfc3339(),
                    session_id: None,
                    role_id: updated.role_id,
                    user_status_id: updated.user_status_id,
                    first_name: updated.first_name,
                    last_name: updated.last_name,
                    gender: updated.gender.as_ref().map(gender_to_string),
                    date_of_birth: updated.date_of_birth.map(|d| d.to_string()),
                    user_status: resolve_status_code(&status_map, updated.user_status_id),
                }],
            }))
        }
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
