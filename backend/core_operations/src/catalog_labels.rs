/// Catalogue labels use sentence case; sizes, product titles and SKUs are separate.
pub fn normalize_label(value: &str) -> String {
    let lower = value.trim().to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_label;

    #[test]
    fn sentence_case_is_independent_of_input_case() {
        assert_eq!(normalize_label("  mENS KURTA  "), "Mens kurta");
        assert_eq!(normalize_label("KANJIVARAM SILK"), "Kanjivaram silk");
        assert_eq!(normalize_label(""), "");
    }
}
