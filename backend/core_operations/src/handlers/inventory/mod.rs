use tonic::Status;

/// Pieces that come back are added to the number in stock, so a negative one would swallow them.
#[allow(clippy::result_large_err)]
fn check_not_negative(numbers: [Option<i64>; 2]) -> Result<(), Status> {
    if numbers.into_iter().flatten().any(|number| number < 0) {
        return Err(Status::invalid_argument(
            "Stock and reorder level must be 0 or more",
        ));
    }
    Ok(())
}

pub mod create_inventory_item;
pub use create_inventory_item::*;

pub mod search_inventory_item;
pub use search_inventory_item::*;

pub mod update_inventory_item;
pub use update_inventory_item::*;

pub mod delete_inventory_item;
pub use delete_inventory_item::*;
