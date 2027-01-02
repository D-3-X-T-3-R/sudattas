use proto::proto::core::{
    CapturePaymentRequest, CreatePaymentIntentRequest, GetPaymentIntentRequest,
    PaymentIntentResponse, SearchPaymentIntentRequest, VerifyRazorpayPaymentRequest,
    VerifyRazorpayPaymentResponse,
};
use tracing::instrument;

use super::schema::{
    CapturePayment, GetPaymentIntent, NewPaymentIntent, PaymentIntent, SearchPaymentIntent,
    VerifyRazorpayPaymentInput, VerifyRazorpayPaymentResult,
};
use crate::resolvers::{
    error::GqlError,
    grpc_client,
    utils::{connect_grpc_client, parse_i64, parse_optional_id, to_option_i64},
};

fn payment_intent_response_to_gql(p: PaymentIntentResponse) -> PaymentIntent {
    PaymentIntent {
        intent_id: p.intent_id.to_string(),
        razorpay_order_id: p.razorpay_order_id,
        razorpay_key_id: p.razorpay_key_id,
        order_id: p.order_id.map(|v| v.to_string()),
        user_id: p.user_id.map(|v| v.to_string()),
        amount_paise: p.amount_paise.to_string(),
        currency: p.currency,
        status: p.status,
        razorpay_payment_id: p.razorpay_payment_id,
        created_at: p.created_at,
        expires_at: p.expires_at,
        gateway_fee_paise: p.gateway_fee_paise.map(|v| v.to_string()),
        gateway_tax_paise: p.gateway_tax_paise.map(|v| v.to_string()),
    }
}

#[instrument(skip_all)]
pub(crate) async fn create_payment_intent(
    input: NewPaymentIntent,
    request_id: Option<&str>,
) -> Result<Vec<PaymentIntent>, GqlError> {
    let mut client = grpc_client::connect_grpc_client_with_metadata(request_id).await?;
    let response = client
        .create_payment_intent(CreatePaymentIntentRequest {
            order_id: parse_i64(&input.order_id, "order id")?,
            user_id: parse_i64(&input.user_id, "user id")?,
            amount_paise: parse_i64(&input.amount_paise, "amount_paise")?,
            currency: input.currency,
            razorpay_order_id: input.razorpay_order_id.filter(|s| !s.is_empty()),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(payment_intent_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn capture_payment(
    input: CapturePayment,
    request_id: Option<&str>,
) -> Result<Vec<PaymentIntent>, GqlError> {
    let mut client = grpc_client::connect_grpc_client_with_metadata(request_id).await?;
    let response = client
        .capture_payment(CapturePaymentRequest {
            intent_id: parse_i64(&input.intent_id, "intent id")?,
            razorpay_payment_id: input.razorpay_payment_id,
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(payment_intent_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn get_payment_intent(
    input: GetPaymentIntent,
) -> Result<Vec<PaymentIntent>, GqlError> {
    let mut client = connect_grpc_client().await?;
    let response = client
        .get_payment_intent(GetPaymentIntentRequest {
            intent_id: input.intent_id.as_deref().and_then(|s| s.parse().ok()),
            order_id: input.order_id.as_deref().and_then(|s| s.parse().ok()),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(payment_intent_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn search_payment_intent(
    input: SearchPaymentIntent,
) -> Result<Vec<PaymentIntent>, GqlError> {
    let order_id = parse_optional_id(input.order_id, "order id")?;
    let user_id = parse_optional_id(input.user_id, "user id")?;
    let mut client = connect_grpc_client().await?;
    let response = client
        .search_payment_intent(SearchPaymentIntentRequest {
            order_id,
            user_id,
            razorpay_order_id: input.razorpay_order_id.filter(|s| !s.is_empty()),
            razorpay_payment_id: input.razorpay_payment_id.filter(|s| !s.is_empty()),
            status: input.status.filter(|s| !s.is_empty()),
            limit: to_option_i64(input.limit),
            offset: to_option_i64(input.offset),
        })
        .await?;
    Ok(response
        .into_inner()
        .items
        .into_iter()
        .map(payment_intent_response_to_gql)
        .collect())
}

#[instrument(skip_all)]
pub(crate) async fn verify_razorpay_payment(
    input: VerifyRazorpayPaymentInput,
    request_id: Option<&str>,
) -> Result<VerifyRazorpayPaymentResult, GqlError> {
    let mut client = grpc_client::connect_grpc_client_with_metadata(request_id).await?;
    let response: VerifyRazorpayPaymentResponse = client
        .verify_razorpay_payment(VerifyRazorpayPaymentRequest {
            order_id: parse_i64(&input.order_id, "order id")?,
            razorpay_payment_id: input.razorpay_payment_id,
            razorpay_order_id: input.razorpay_order_id,
            razorpay_signature: input.razorpay_signature,
        })
        .await?
        .into_inner();
    Ok(VerifyRazorpayPaymentResult {
        verified: response.verified,
        payment_intent: response.payment_intent.map(payment_intent_response_to_gql),
    })
}
