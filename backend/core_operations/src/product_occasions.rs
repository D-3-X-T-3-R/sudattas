use crate::catalog_labels::normalize_label;

/// New values are JSON arrays; old clients can still submit one occasion name.
pub fn normalize(value: &str) -> Result<Option<String>, &'static str> {
    let value = value.trim();
    let names: Vec<String> = if value.starts_with('[') {
        serde_json::from_str(value).map_err(|_| "Choose valid occasions")?
    } else if value.is_empty() {
        vec![]
    } else {
        vec![value.to_string()]
    };
    if names.len() > 20 {
        return Err("Choose up to 20 occasions");
    }
    let mut selected = Vec::new();
    for name in names {
        let name = normalize_label(&name);
        if name.is_empty() {
            continue;
        }
        if name.chars().count() > 100 {
            return Err("Occasion names must not exceed 100 characters");
        }
        if !selected.contains(&name) {
            selected.push(name);
        }
    }
    if selected.is_empty() {
        return Ok(None);
    }
    serde_json::to_string(&selected)
        .map(Some)
        .map_err(|_| "Could not save occasions")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_legacy_names_and_normalizes_each_selected_occasion() {
        assert_eq!(
            normalize("wEDDING").unwrap().as_deref(),
            Some(r#"["Wedding"]"#)
        );
        assert_eq!(
            normalize(r#"["wEDDING","FESTIVE","Wedding"]"#)
                .unwrap()
                .as_deref(),
            Some(r#"["Wedding","Festive"]"#)
        );
        assert_eq!(normalize("[]").unwrap(), None);
        assert!(normalize("[broken").is_err());
        assert!(normalize("[1]").is_err());
    }
}
