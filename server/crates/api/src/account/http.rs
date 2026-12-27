//! `GET /v1/users/me/export` and `DELETE /v1/users/me`.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use time::OffsetDateTime;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{delete, export};
use crate::{
    AppState,
    auth::{CurrentUser, cleared_cookie},
    error::ApiError,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(export_me))
        .routes(routes!(delete_me))
}

/// A ZIP file.
#[derive(ToSchema)]
#[schema(value_type = String, format = Binary)]
#[expect(dead_code, reason = "only describes the file in the OpenAPI document")]
struct ZipFile(Vec<u8>);

/// Everything stored about the user, as a ZIP.
///
/// Holds `partcycle.json` with all data, the same as one CSV file per table,
/// and a `README.txt` that explains them. Secrets, such as the access to
/// linked accounts, are left out.
#[utoipa::path(
    get,
    path = "/users/me/export",
    tag = "auth",
    responses(
        (status = 200, description = "The ZIP file", body = ZipFile, content_type = "application/zip",
            headers(("Content-Disposition" = String, description = "With a file name"))),
    ),
)]
async fn export_me(State(state): State<AppState>, auth: CurrentUser) -> Result<Response, ApiError> {
    let now = OffsetDateTime::now_utc();
    let zip = export::export(&state.db, auth.user_id, now).await?;
    let disposition = format!(
        "attachment; filename=\"partcycle-export-{}.zip\"",
        now.date()
    );
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_owned()),
        (header::CONTENT_DISPOSITION, disposition),
    ];
    Ok((headers, zip).into_response())
}

/// Delete the account with everything in it, for good.
///
/// Ends all sessions and gives back the access to linked accounts. The same
/// address can sign up again, with an empty account.
#[utoipa::path(
    delete,
    path = "/users/me",
    tag = "auth",
    responses((status = 204, description = "Deleted, cookie cleared")),
)]
async fn delete_me(State(state): State<AppState>, auth: CurrentUser) -> Result<Response, ApiError> {
    delete::delete(&state, auth.user_id).await?;
    let cookie = cleared_cookie(state.cookie_secure);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}
