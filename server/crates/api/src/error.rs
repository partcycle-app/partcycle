//! Errors as RFC 9457 problem details (`application/problem+json`).
//!
//! Every error response has the shape
//! `{"type": "about:blank", "title": "...", "status": 401, "code": "invalid_code"}`.
//! `code` is stable and meant for clients; `title` is the HTTP reason phrase.

use axum::{
    Json,
    extract::{
        FromRequest, FromRequestParts, Request, multipart::MultipartError, rejection::JsonRejection,
    },
    http::{HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use domain::error::Violation;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

/// Problem details (RFC 9457), as documented in the OpenAPI description.
#[derive(Serialize, ToSchema)]
pub struct Problem {
    /// Always `about:blank`.
    #[schema(example = "about:blank")]
    pub r#type: String,
    /// HTTP reason phrase. Not meant for branching, use `code`.
    #[schema(example = "Not Found")]
    pub title: String,
    #[schema(example = 404)]
    pub status: u16,
    /// Stable machine-readable error code.
    #[schema(example = "not_found")]
    pub code: String,
    /// With `duplicate_activity` and `activity_overlap`: the activities the
    /// request clashes with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicts: Option<Vec<Uuid>>,
}

#[derive(Debug)]
pub enum ApiError {
    /// A client error with a status and a stable machine-readable code.
    Client {
        status: StatusCode,
        code: &'static str,
    },
    /// 409 naming the resources the request clashes with (`conflicts`).
    Conflicting {
        code: &'static str,
        conflicts: Vec<Uuid>,
    },
    /// 401 without a (valid) session.
    Unauthenticated,
    /// 429, with the number of seconds after which a retry can succeed.
    TooManyRequests { retry_after: u64 },
    /// 500; details only go to the log.
    Internal(anyhow::Error),
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str) -> Self {
        Self::Client { status, code }
    }

    /// 404: the resource does not exist or belongs to another user.
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found")
    }

    /// 422 with the given code.
    pub fn invalid(code: &'static str) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, code)
    }

    /// 409 with the given code.
    pub fn conflict(code: &'static str) -> Self {
        Self::new(StatusCode::CONFLICT, code)
    }

    /// 413: more than one request may hold.
    pub fn payload_too_large() -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
    }

    /// A multipart body that cannot be read, or is larger than allowed.
    pub fn multipart(err: MultipartError) -> Self {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self::payload_too_large()
        } else {
            Self::new(StatusCode::BAD_REQUEST, "malformed_body")
        }
    }

    /// A broken rule of the domain: 409 where the request is fine but the
    /// rule's state or kind forbids it, else 422.
    pub fn violation(v: Violation) -> Self {
        match v {
            Violation::DeferralLimit => Self::conflict(v.code()),
            Violation::KindNotAllowed
            | Violation::InvalidValue
            | Violation::InvalidLimit
            | Violation::NoInterval
            | Violation::InvalidInterval
            | Violation::UnitIntervalMissing
            | Violation::SourceWithoutInterval
            | Violation::IntervalsNotOwn
            | Violation::NoExtension
            | Violation::WrongUnit
            | Violation::InvalidExtension
            | Violation::IntervalNotOnRule
            | Violation::ConditionNotAllowed => Self::invalid(v.code()),
        }
    }

    /// 503: this server is not set up for the feature (missing
    /// configuration), whatever the request.
    pub fn not_configured(code: &'static str) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, code)
    }

    /// 409 with the given code and the ids it clashes with.
    pub fn conflicting(code: &'static str, conflicts: Vec<Uuid>) -> Self {
        Self::Conflicting { code, conflicts }
    }
}

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(err: E) -> Self {
        Self::Internal(err.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            Self::Client { status, code } => (*status, *code),
            Self::Conflicting { code, .. } => (StatusCode::CONFLICT, *code),
            Self::Unauthenticated => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::TooManyRequests { .. } => (StatusCode::TOO_MANY_REQUESTS, "too_many_requests"),
            Self::Internal(err) => {
                // Not `?err`: the details of a database error hold the values
                // of the row, e.g. an email address.
                tracing::error!(error = format!("{err:#}"), "request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        let mut body = json!({
            "type": "about:blank",
            "title": status.canonical_reason().unwrap_or("Error"),
            "status": status.as_u16(),
            "code": code,
        });
        if let Self::Conflicting { conflicts, .. } = &self {
            body["conflicts"] = json!(conflicts);
        }
        let mut res = (status, Json(body)).into_response();
        let headers = res.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        match self {
            Self::Unauthenticated => {
                headers.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            }
            Self::TooManyRequests { retry_after } => {
                headers.insert(header::RETRY_AFTER, HeaderValue::from(retry_after));
            }
            _ => {}
        }
        res
    }
}

/// JSON request body whose rejections are problem details as well
/// (`malformed_body` for 400, `invalid_body` for 422, `unsupported_media_type` for 415).
pub struct JsonBody<T>(pub T);

impl<S, T> FromRequest<S> for JsonBody<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => {
                let code = match &rejection {
                    JsonRejection::JsonDataError(_) => "invalid_body",
                    JsonRejection::MissingJsonContentType(_) => "unsupported_media_type",
                    _ if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
                        return Err(ApiError::payload_too_large());
                    }
                    _ => "malformed_body",
                };
                Err(ApiError::new(rejection.status(), code))
            }
        }
    }
}

/// Query string whose rejections are problem details (`invalid_query`, 422).
pub struct QueryParams<T>(pub T);

impl<S, T> FromRequestParts<S> for QueryParams<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        axum::extract::Query::<T>::from_request_parts(parts, state)
            .await
            .map(|q| Self(q.0))
            .map_err(|_| ApiError::invalid("invalid_query"))
    }
}

/// The `{id}` path segment. An id that is not a UUID cannot exist, so it is a 404.
pub struct IdPath(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for IdPath {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        axum::extract::Path::<Uuid>::from_request_parts(parts, state)
            .await
            .map(|p| Self(p.0))
            .map_err(|_| ApiError::not_found())
    }
}
