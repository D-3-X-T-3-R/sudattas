//! Unit tests for db_errors mapping functions.

use core_operations::auth::AuthError;
use core_operations::handlers::db_errors::{map_auth_error_to_status, map_db_error_to_status};
use sea_orm::DbErr;

#[test]
fn map_auth_error_to_status_covers_all_variants() {
    let status = map_auth_error_to_status(AuthError::HashingError("oops".into()));
    assert_eq!(status.code(), tonic::Code::Internal);

    let status = map_auth_error_to_status(AuthError::VerificationFailed);
    assert_eq!(status.code(), tonic::Code::Unauthenticated);

    let status = map_auth_error_to_status(AuthError::InvalidHashFormat);
    assert_eq!(status.code(), tonic::Code::Internal);

    let status = map_auth_error_to_status(AuthError::UserNotFound);
    assert_eq!(status.code(), tonic::Code::NotFound);

    let status = map_auth_error_to_status(AuthError::InvalidCredentials);
    assert_eq!(status.code(), tonic::Code::Unauthenticated);

    let status = map_auth_error_to_status(AuthError::AccountInactive);
    assert_eq!(status.code(), tonic::Code::FailedPrecondition);

    let status = map_auth_error_to_status(AuthError::AccountLocked);
    assert_eq!(status.code(), tonic::Code::FailedPrecondition);
}

#[test]
fn map_db_error_to_status_maps_not_found_and_custom() {
    let status = map_db_error_to_status(DbErr::RecordNotFound("missing".into()));
    assert_eq!(status.code(), tonic::Code::NotFound);

    let status = map_db_error_to_status(DbErr::Custom("boom".into()));
    assert_eq!(status.code(), tonic::Code::Internal);
}

/// A deadlock while reading and locking a row must stay recognisable, or the retry never happens.
#[test]
fn a_deadlock_on_a_locking_read_is_recognised() {
    use core_operations::handlers::db_errors::is_deadlock_status;
    use sea_orm::RuntimeErr;
    let read = |message: &str| {
        map_db_error_to_status(DbErr::Query(RuntimeErr::Internal(message.to_string())))
    };
    let deadlock =
        read("1213 (40001): Deadlock found when trying to get lock; try restarting transaction");
    assert!(is_deadlock_status(&deadlock), "{deadlock}");
    // Any other failed read stays private, and is not repeated.
    let other = read("1054 (42S22): Unknown column 'secret' in 'field list'");
    assert_eq!(other.message(), "Database query error");
    assert!(!is_deadlock_status(&other));
    let unrelated = tonic::Status::internal("order 1213 has no items");
    assert!(!is_deadlock_status(&unrelated));
}
