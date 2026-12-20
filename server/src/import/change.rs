//! Changes of categories, tags and reasons made on the Import page. A change rewrites the values of its
//! row before the row is read again, so it goes through exactly the checks that the same value
//! in the file would.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use utoipa::ToSchema;

use super::file::{self, Column, Kind, Row};
use crate::categories::CategoryType;
use crate::error::{ApiError, ApiResult};
use crate::ledger::Reason;

/// The category and tags, or the reason, that the user chose for one row.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowChange {
    /// The line of the row, as the check gives it.
    pub line: u64,
    /// No category, which only a transfer can have.
    pub category: Option<ChangedCategory>,
    /// All tags of the row, by name.
    #[serde(default)]
    #[schema(required = false)]
    pub tags: Vec<String>,
    /// For an interest, dividend, costs or change row: its reason, which becomes its type. Such a
    /// row has no category and no tags.
    pub reason: Option<Reason>,
}

/// A category by its name, which may be new. Money in becomes income with an income category
/// and a refund with an expense category.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangedCategory {
    pub name: String,
    pub r#type: CategoryType,
}

/// Applies the changes to the rows that the file was read into. A change names a row by its
/// line. An added side of a transfer shares the line of its entry, so a line names the entry.
pub fn apply(rows: &mut [Row], changes: &[RowChange]) -> ApiResult<()> {
    let at: HashMap<u64, usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.added)
        .map(|(i, row)| (row.line, i))
        .collect();
    let mut seen = HashSet::new();
    for (i, change) in changes.iter().enumerate() {
        let invalid = |field: &str, message: &str| {
            ApiError::invalid(format!("changes[{i}].{field}"), message)
        };
        let row = *at
            .get(&change.line)
            .ok_or_else(|| invalid("line", "No row of the file starts on this line."))?;
        if !seen.insert(change.line) {
            return Err(invalid("line", "This line has another change."));
        }
        let kind = match rows[row].kind {
            Some(Kind::Value) => {
                return Err(invalid("line", "A value update has no category or tags."));
            }
            Some(kind) => kind,
            None => {
                return Err(invalid(
                    "line",
                    "The type of this row is unknown. Correct it in the file.",
                ));
            }
        };
        if kind.is_change() {
            if change.category.is_some() {
                return Err(invalid("category", "A value change has no category."));
            }
            if !change.tags.is_empty() {
                return Err(invalid("tags", "A value change has no tags."));
            }
        } else if change.reason.is_some() {
            return Err(invalid("reason", "Only a value change has a reason."));
        }
        if change.reason == Some(Reason::Dividend)
            && rows[row].amount.is_some_and(|a| !a.is_positive())
        {
            return Err(invalid("reason", "A dividend is above zero."));
        }
        let money_in = matches!(kind, Kind::Income | Kind::Refund)
            && rows[row].amount.is_some_and(|a| a.is_positive());
        let changed = match &change.category {
            Some(category) if money_in => match category.r#type {
                CategoryType::Income => Kind::Income,
                CategoryType::Expense => Kind::Refund,
            },
            _ => kind,
        };
        if let Some(category) = &change.category {
            let wanted = match changed {
                Kind::Income => CategoryType::Income,
                _ => CategoryType::Expense,
            };
            if category.r#type != wanted {
                let message = match wanted {
                    CategoryType::Income => "Income has an income category.",
                    CategoryType::Expense => "This row has an expense category.",
                };
                return Err(invalid("category", message));
            }
        }
        if change.tags.iter().any(|t| t.contains(';')) {
            return Err(invalid("tags", "A tag name has no semicolon."));
        }

        let old = &rows[row];
        let mut values = old.values.clone();
        values[Column::Category as usize] = change
            .category
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default();
        values[Column::Tags as usize] = change.tags.join(";");
        if let Some(reason) = change.reason {
            values[Column::Type as usize] = Kind::of_reason(reason).name().to_owned();
        } else if changed != kind {
            values[Column::Type as usize] = match changed {
                Kind::Income => "income",
                _ => "refund",
            }
            .to_owned();
        }
        let original = old.original.clone().unwrap_or_else(|| old.values.clone());
        if values == original {
            continue;
        }
        // Errors that came from outside the row, such as those of a statement's account.
        let own = file::parse(old.line, old.values.clone()).errors;
        let others: Vec<_> = old
            .errors
            .iter()
            .filter(|e| !own.contains(e))
            .cloned()
            .collect();
        let mut new = file::parse(old.line, values);
        new.bank_number = old.bank_number.clone();
        new.added = old.added;
        new.original = Some(original);
        if old.to_sort {
            new.sort_later();
        }
        for error in others {
            new.error(error.column, error.message);
        }
        rows[row] = new;
    }
    Ok(())
}
