//! Errors as the API returns them.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

use crate::money::Money;

/// Body of every error response.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    /// Stable code for programs.
    pub code: &'static str,
    /// Explanation for people.
    pub message: String,
    /// Input field that caused the error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// Transfer that the entry belongs to, with the code `part_of_transfer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer_id: Option<i64>,
}

#[derive(Debug)]
pub enum ApiError {
    Unauthenticated,
    WrongLogin,
    NotFound,
    MethodNotAllowed,
    /// The change is based on an outdated copy.
    VersionConflict,
    NameTaken,
    /// The payslip was saved before.
    AlreadySaved,
    /// The record is used and can only be archived.
    InUse(&'static str),
    /// The category still has money in the budget, or is overspent.
    HasMoney(Vec<Money>),
    PartOfTransfer(i64),
    /// The entry belongs to an account and is changed there.
    PartOfAccount,
    NotJson,
    Invalid {
        field: Option<String>,
        message: String,
    },
    Internal(anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn invalid(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Invalid {
            field: Some(field.into()),
            message: message.into(),
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut field = None;
        let mut transfer_id = None;
        let (status, code, message) = match self {
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Please log in.".into(),
            ),
            Self::WrongLogin => (
                StatusCode::UNAUTHORIZED,
                "wrong_login",
                "The name or the password is wrong.".into(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "This record does not exist.".into(),
            ),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "This action is not supported.".into(),
            ),
            Self::VersionConflict => (
                StatusCode::CONFLICT,
                "version_conflict",
                "This record was changed elsewhere. Reload it and try again.".into(),
            ),
            Self::NameTaken => {
                field = Some("name".into());
                (
                    StatusCode::CONFLICT,
                    "name_taken",
                    "This name is already taken.".into(),
                )
            }
            Self::AlreadySaved => (
                StatusCode::CONFLICT,
                "already_saved",
                "This payslip is already saved.".into(),
            ),
            Self::InUse(what) => (
                StatusCode::CONFLICT,
                "in_use",
                format!("This {what} is used and cannot be deleted. Archive it instead."),
            ),
            Self::HasMoney(left) => {
                let step = |money: Money| {
                    if money.amount.is_negative() {
                        let missing = Money::new(money.amount.abs(), money.currency);
                        format!("cover the missing {missing}")
                    } else {
                        format!("move the remaining {money}")
                    }
                };
                let steps: Vec<String> = left.into_iter().map(step).collect();
                let steps = steps.join(" and ");
                (
                    StatusCode::CONFLICT,
                    "has_money",
                    format!("Before archiving this category, {steps} in the budget."),
                )
            }
            Self::PartOfTransfer(id) => {
                transfer_id = Some(id);
                (
                    StatusCode::CONFLICT,
                    "part_of_transfer",
                    "This entry is one side of a transfer. Change or delete the transfer.".into(),
                )
            }
            Self::PartOfAccount => (
                StatusCode::CONFLICT,
                "part_of_account",
                "Opening balances and value updates are changed in the account.".into(),
            ),
            Self::NotJson => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "not_json",
                "The content type must be application/json.".into(),
            ),
            Self::Invalid { field: f, message } => {
                field = f;
                (StatusCode::UNPROCESSABLE_ENTITY, "invalid", message)
            }
            Self::Internal(error) => {
                tracing::error!("request failed: {error:#}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "Something went wrong. Nothing was saved.".into(),
                )
            }
        };
        let body = ErrorBody {
            code,
            message,
            field,
            transfer_id,
        };
        (status, Json(body)).into_response()
    }
}

/// Reports a duplicate name as such, and any other database error as internal.
pub fn name_taken(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(e) if e.is_unique_violation() => ApiError::NameTaken,
        _ => error.into(),
    }
}
