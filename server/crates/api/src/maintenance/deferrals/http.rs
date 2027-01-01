//! `/v1/service-rules/{id}/deferrals`.

use axum::{Json, extract::State, http::StatusCode};
use domain::deferral::Requested;
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::store::{self, CreatedDeferral, Deferral};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem},
    pagination::Page,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_deferrals, create_deferral))
        .routes(routes!(delete_deferral))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateDeferral {
    /// Metres. Intervals of the rule that are left out move by the same
    /// share of their length as the largest one given.
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_distance: Option<i64>,
    /// Seconds.
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_moving_time: Option<i32>,
    #[serde(default)]
    #[schema(minimum = 1)]
    extend_days: Option<i32>,
    /// What the inspection found, e.g. "tread still fine, no cuts".
    #[serde(default)]
    notes: Option<String>,
}

impl CreateDeferral {
    fn requested(&self) -> Requested {
        Requested {
            distance: self.extend_distance,
            moving_time: self.extend_moving_time.map(i64::from),
            days: self.extend_days.map(i64::from),
        }
    }
}

/// Push a service rule back after checking the part.
///
/// Records an inspection of the component ("checked, still fine") and
/// pushes the rule's due point back for its current cycle by a fixed amount
/// in the rule's `push_back_unit` (`extend_distance` for waxing,
/// `extend_days` for sealant); other units are refused (`422 wrong_unit`).
/// Every interval of the rule moves, and one that is overdue first catches
/// up to now, so the rule is no longer due afterwards. The next service of
/// the rule's kind starts a fresh cycle without the extension. The rule is
/// reminded again when it becomes due again.
///
/// Allowed for rules whose `deferral` is `allowed`; `limited` rules
/// (safety-relevant work such as bleeding brakes) can move at most half of
/// each interval per cycle; for `measure_instead` rules record the
/// measurement named in `measured_by`.
#[utoipa::path(
    post,
    path = "/service-rules/{id}/deferrals",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    request_body = CreateDeferral,
    responses(
        (status = 201, description = "Recorded; with the rule's new state", body = CreatedDeferral),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`measure_instead`: wear of this part only shows with a tool, record a measurement; `deferral_limit`: a safety-relevant rule cannot move further in this cycle; `rule_not_started`: the rule's `starts_at` lies ahead; `noted_dry`: the user noted that the chain sounds dry", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`no_extension`, `wrong_unit` (only the rule's `push_back_unit`), `invalid_extension`, `interval_not_on_rule` or `invalid_notes`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_deferral(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<CreateDeferral>,
) -> Result<(StatusCode, Json<CreatedDeferral>), ApiError> {
    let mut tx = state.db.begin().await?;
    let created = store::create(
        &mut tx,
        auth.user_id,
        id,
        req.requested(),
        req.notes.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// List the inspections that pushed a rule back.
///
/// All deferrals of the rule's component and kind, newest first, also
/// those of earlier cycles (before `status.counted_from`). A rule is
/// deferred a few times per cycle at most, so this is a single page.
#[utoipa::path(
    get,
    path = "/service-rules/{id}/deferrals",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 200, description = "Deferrals, newest first", body = Page<Deferral>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_deferrals(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Page<Deferral>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(Page::single(
        store::of_rule(&mut db, auth.user_id, id).await?,
    )))
}

/// Delete a deferral, e.g. one recorded by mistake.
///
/// The rule it pushed back is due as before again.
#[utoipa::path(
    delete,
    path = "/service-rule-deferrals/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Deferral id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_deferral(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
