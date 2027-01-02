use proto::proto::core::{
    CreateOrderEventRequest, GetOrderEventsRequest, OrderEventResponse, SearchOrderEventsRequest,
};
use tracing::instrument;

use super::schema::{NewOrderEvent, OrderEvent, SearchOrderEvents};
use crate::resolvers::{
    error::GqlError,
    utils::{connect_grpc_client, parse_i64, parse_optional_id, to_option_i64},
};

fn event_response_to_gql(e: OrderEventResponse) -> OrderEvent {
    OrderEvent {
        event_id: e.event_id.to_string(),
        order_id: e.order_id.to_string(),
        event_type: e.event_type,
        from_status: e.from_status,
        to_status: e.to_status,
        actor_type: e.actor_type,
        message: e.message,
        created_at: e.created_at,
    }
}

#[instrument(skip_all)]
pub(crate) async fn get_order_events(order_id: String) -> Result<Vec<OrderEvent>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .get_order_events(GetOrderEventsRequest {
            order_id: parse_i64(&order_id, "order id")?,
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(event_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn create_order_event(input: NewOrderEvent) -> Result<Vec<OrderEvent>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .create_order_event(CreateOrderEventRequest {
            order_id: parse_i64(&input.order_id, "order id")?,
            event_type: input.event_type,
            from_status: input.from_status,
            to_status: input.to_status,
            actor_type: input.actor_type,
            message: input.message,
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(event_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn search_order_events(
    input: SearchOrderEvents,
) -> Result<Vec<OrderEvent>, GqlError> {
    // Core reads a missing order id as "every order", so an unreadable one must be an error.
    let order_id = parse_optional_id(input.order_id, "order id")?;
    let mut client = connect_grpc_client().await?;
    let response = client
        .search_order_events(SearchOrderEventsRequest {
            order_id,
            limit: to_option_i64(input.limit)
                .map(|limit| limit.clamp(1, crate::graphql_limits::MAX_PAGE_SIZE)),
            offset: to_option_i64(input.offset),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(event_response_to_gql)
        .collect())
}
