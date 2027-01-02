use crate::handlers::db_errors::map_db_error_to_status;
use sea_orm::DbErr;
use tonic::{Code, Status};

fn save_error(error: DbErr) -> Status {
    let status = map_db_error_to_status(error);
    if status.code() == Code::AlreadyExists {
        return Status::already_exists("A role with this name already exists");
    }
    status
}

pub mod create_user_role;
pub use create_user_role::*;

pub mod search_user_role;
pub use search_user_role::*;

pub mod update_user_role;
pub use update_user_role::*;

pub mod delete_user_role;
pub use delete_user_role::*;
