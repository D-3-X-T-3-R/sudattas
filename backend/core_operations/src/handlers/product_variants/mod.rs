use tonic::Status;

/// The extra price of a size or colour, as the database stores it.
#[allow(clippy::result_large_err)]
fn checked_extra_price(paise: Option<i64>) -> Result<Option<i32>, Status> {
    paise
        .map(|paise| {
            i32::try_from(paise)
                .ok()
                .filter(|paise| *paise >= 0)
                .ok_or_else(|| {
                    Status::invalid_argument(
                        "The extra price must be 0 or more and within the supported maximum",
                    )
                })
        })
        .transpose()
}

mod variant_duplicate_check;
pub(crate) use variant_duplicate_check::ensure_no_duplicate_variant;

pub mod create_product_variant;
pub use create_product_variant::*;

pub mod search_product_variant;
pub use search_product_variant::*;

pub mod update_product_variant;
pub use update_product_variant::*;

pub mod delete_product_variant;
pub use delete_product_variant::*;
