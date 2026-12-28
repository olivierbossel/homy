use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    Conflict(String),
    /// What the member was changing was changed by someone else since they opened it.
    #[error("{0}")]
    Changed(String),
    #[error("{0}")]
    TooMany(String),
    #[error("{0}")]
    Unavailable(String),
    /// A byte range past the end of a file of this size.
    #[error("range not satisfiable")]
    RangeNotSatisfiable(u64),
    /// Details are logged, never sent to the client.
    #[error("{0}")]
    Internal(String),
}

impl Error {
    pub fn not_found(what: &str) -> Self {
        Self::NotFound(format!("{what} not found"))
    }
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }
    pub fn internal(err: impl std::fmt::Display) -> Self {
        Self::Internal(err.to_string())
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::Conflict(_) | Self::Changed(_) => StatusCode::CONFLICT,
            Self::TooMany(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::RangeNotSatisfiable(_) => StatusCode::RANGE_NOT_SATISFIABLE,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::Validation(_) => "validation",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::Conflict(_) => "conflict",
            Self::Changed(_) => "changed",
            Self::TooMany(_) => "too_many",
            Self::Unavailable(_) => "unavailable",
            Self::RangeNotSatisfiable(_) => "range",
            Self::Internal(_) => "internal",
        }
    }
}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::NotFound("resource not found".into()),
            sqlx::Error::Database(db) if db.is_unique_violation() => {
                Self::Conflict("resource already exists".into())
            }
            sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                Self::Validation("referenced resource does not exist".into())
            }
            _ => Self::internal(err),
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
}

/// The code of the error an answer carries, for the logs.
#[derive(Debug, Clone, Copy)]
pub struct ErrorCode(pub &'static str);

/// The answer to a failure whose details were logged already.
pub fn internal_answer() -> Response {
    answer(
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal",
        "internal server error".into(),
    )
}

fn answer(status: StatusCode, code: &'static str, message: String) -> Response {
    let body = ErrorBody {
        error: ErrorDetail {
            code: code.into(),
            message,
        },
    };
    let mut r = (status, Json(body)).into_response();
    r.extensions_mut().insert(ErrorCode(code));
    r
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let message = match &self {
            Self::Internal(inner) => {
                tracing::error!(error = %inner, "internal error");
                "internal server error".to_string()
            }
            other => other.to_string(),
        };
        let mut r = answer(self.status(), self.code(), message);
        if let Self::RangeNotSatisfiable(total) = self
            && let Ok(v) = format!("bytes */{total}").parse()
        {
            r.headers_mut().insert(axum::http::header::CONTENT_RANGE, v);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_status_and_code() {
        let e = Error::not_found("invoice");
        assert_eq!(e.status(), StatusCode::NOT_FOUND);
        assert_eq!(e.code(), "not_found");
        assert_eq!(e.to_string(), "invoice not found");
        assert_eq!(Error::validation("x").status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn internal_hides_details() {
        let resp = Error::internal("secret db password").into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
