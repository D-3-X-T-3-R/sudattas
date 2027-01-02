use core_db_entities::entity::products;
use sea_orm::{ActiveValue, ConnectionTrait, EntityTrait, QuerySelect};
use tonic::Status;

pub const MAX_PRODUCT_CODE_LEN: usize = 64;
pub const MAX_SKU_COST_PAISE: i64 = 9_999_000;

/// Keep cost-coded identifiers out of image URLs and customer-visible carrier documents.
/// Legacy references retain their existing behavior.
pub fn public_reference(sku: Option<&str>, fallback: &str) -> String {
    sku.map(str::trim)
        .filter(|sku| !sku.is_empty() && !sku.starts_with("SDB_"))
        .unwrap_or(fallback)
        .to_string()
}

pub fn normalize_product_code(code: &str) -> Result<String, &'static str> {
    let code = code.trim();
    if code.is_empty() {
        return Err("Product code is required");
    }
    let legacy = code.bytes().all(|c| c.is_ascii_alphanumeric());
    let generated = code.split_once('_').is_some_and(|(initials, hash)| {
        !initials.is_empty()
            && initials.bytes().all(|c| c.is_ascii_alphabetic())
            && hash.len() == 6
            && hash.bytes().all(|c| c.is_ascii_alphanumeric())
    });
    if code.len() > MAX_PRODUCT_CODE_LEN || !(legacy || generated) {
        return Err("Product code must be alphanumeric or INITIALS_HASH with a six-character hash, up to 64 characters");
    }
    Ok(code.to_ascii_uppercase())
}

/// Round upward to the next ten rupees, using integer paise to avoid float errors.
pub fn generate(category_id: i64, cost_paise: i64, code: &str) -> Result<String, &'static str> {
    if category_id <= 0 {
        return Err("Select a valid category for the SKU");
    }
    if !(0..=MAX_SKU_COST_PAISE).contains(&cost_paise) {
        return Err("A four-digit SKU cost code supports a cost price up to ₹99,990");
    }
    let code = normalize_product_code(code)?;
    let cost_code = (cost_paise + 999) / 1000;
    Ok(format!("SDB_C{category_id:03}_{cost_code:04}_{code}"))
}

/// An explicitly supplied product code regenerates the SKU. Ordinary category/cost
/// edits omit the code and preserve the saved identifier.
pub async fn for_update<C: ConnectionTrait>(
    db: &C,
    product_id: i64,
    category_id: i64,
    cost_paise: i64,
    code: Option<&str>,
) -> Result<ActiveValue<Option<String>>, Status> {
    let Some(code) = code else {
        return Ok(ActiveValue::NotSet);
    };
    products::Entity::find_by_id(product_id)
        .lock_exclusive()
        .one(db)
        .await
        .map_err(crate::handlers::db_errors::map_db_error_to_status)?
        .ok_or_else(|| Status::not_found("Product not found"))?;
    Ok(ActiveValue::Set(Some(
        generate(category_id, cost_paise, code).map_err(Status::invalid_argument)?,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_references_do_not_contain_internal_cost_codes() {
        assert_eq!(
            public_reference(Some("SDB_C003_0056_A1042"), "OD-7"),
            "OD-7"
        );
        assert_eq!(public_reference(None, "P-3"), "P-3");
        assert_eq!(public_reference(Some(" LEGACY-1 "), "OD-7"), "LEGACY-1");
    }
    #[test]
    fn generates_category_cost_and_uppercase_manual_code() {
        assert_eq!(
            generate(3, 55000, "isk_ab12cd").unwrap(),
            "SDB_C003_0055_ISK_AB12CD"
        );
        assert_eq!(
            generate(3, 55000, " a1042 ").unwrap(),
            "SDB_C003_0055_A1042"
        );
        assert_eq!(generate(12, 1200000, "J087").unwrap(), "SDB_C012_1200_J087");
        assert_eq!(generate(1001, 0, "A").unwrap(), "SDB_C1001_0000_A");
    }
    #[test]
    fn rounds_up_including_paise_and_enforces_four_digits() {
        assert_eq!(generate(1, 55100, "A").unwrap(), "SDB_C001_0056_A");
        assert_eq!(generate(1, 55001, "A").unwrap(), "SDB_C001_0056_A");
        assert_eq!(generate(1, 1, "A").unwrap(), "SDB_C001_0001_A");
        assert!(generate(1, MAX_SKU_COST_PAISE, "A")
            .unwrap()
            .contains("_9999_"));
        assert!(generate(1, MAX_SKU_COST_PAISE + 1, "A").is_err());
    }
    #[test]
    fn rejects_invalid_inputs() {
        for code in ["", " ", "A_B", "A-B", "A B", "é"] {
            assert!(generate(1, 0, code).is_err());
        }
        assert!(generate(0, 0, "A").is_err());
        assert!(generate(1, -1, "A").is_err());
        assert!(generate(1, 0, &"A".repeat(65)).is_err());
    }
}
