use super::{created_at_to_string, is_verified_purchase_to_bool, review_status_to_string};
use crate::handlers::db_errors::map_db_error_to_status;
use core_db_entities::entity::{reviews, sea_orm_active_enums::ReviewStatus};
use proto::proto::core::{ReviewResponse, ReviewsResponse, UpdateReviewRequest};
use sea_orm::{ActiveModelTrait, ActiveValue, DatabaseTransaction, EntityTrait};
use tonic::{Request, Response, Status};

pub async fn update_review(
    txn: &DatabaseTransaction,
    request: Request<UpdateReviewRequest>,
) -> Result<Response<ReviewsResponse>, Status> {
    let req = request.into_inner();

    let existing = reviews::Entity::find_by_id(req.review_id)
        .one(txn)
        .await
        .map_err(map_db_error_to_status)?
        .ok_or_else(|| Status::not_found(format!("Review with ID {} not found", req.review_id)))?;

    let model = reviews::ActiveModel {
        review_id: ActiveValue::Set(existing.review_id),
        product_id: ActiveValue::Set(req.product_id.or(existing.product_id)),
        user_id: ActiveValue::Set(req.user_id.or(existing.user_id)),
        rating: ActiveValue::Set(req.rating.unwrap_or(existing.rating as i32) as i8),
        comment: ActiveValue::Set(req.comment.or(existing.comment)),
        // What was approved is no longer what it says.
        review_status: ActiveValue::Set(Some(ReviewStatus::Pending)),
        is_verified_purchase: ActiveValue::Set(existing.is_verified_purchase),
        created_at: ActiveValue::Set(existing.created_at),
    };

    match model.update(txn).await {
        Ok(updated) => Ok(Response::new(ReviewsResponse {
            items: vec![ReviewResponse {
                review_id: updated.review_id,
                product_id: updated.product_id.unwrap_or(0),
                user_id: updated.user_id.unwrap_or(0),
                rating: updated.rating as i32,
                comment: updated.comment.unwrap_or_default(),
                review_status: review_status_to_string(updated.review_status),
                is_verified_purchase: is_verified_purchase_to_bool(updated.is_verified_purchase),
                created_at: created_at_to_string(updated.created_at),
            }],
        })),
        Err(e) => Err(map_db_error_to_status(e)),
    }
}
