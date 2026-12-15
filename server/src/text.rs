//! Cleaning of names and notes.

use crate::error::{ApiError, ApiResult};

/// A name as shown, and the form that decides whether two names are the same.
/// SQLite ignores letter case only for English letters, so the key is made here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub shown: String,
    pub key: String,
}

pub fn name(input: &str) -> ApiResult<Name> {
    let shown = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if shown.is_empty() {
        return Err(ApiError::invalid("name", "Enter a name."));
    }
    if shown.chars().count() > 100 {
        return Err(ApiError::invalid("name", "The name is too long."));
    }
    let key = shown.to_lowercase();
    Ok(Name { shown, key })
}

/// Optional free text. Blank text counts as none.
pub fn optional(field: &str, input: &Option<String>, max: usize) -> ApiResult<Option<String>> {
    let text = input.as_deref().unwrap_or("").trim();
    if text.chars().count() > max {
        return Err(ApiError::invalid(field, "The text is too long."));
    }
    Ok((!text.is_empty()).then(|| text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_ignore_case_in_any_alphabet() {
        assert_eq!(
            name("Groceries").unwrap().key,
            name(" groceries ").unwrap().key
        );
        assert_eq!(name("Продукты").unwrap().key, name("ПРОДУКТЫ").unwrap().key);
        assert_eq!(name(" Food  shop ").unwrap().shown, "Food shop");
        assert!(name("  ").is_err());
    }
}
