//! `/v1/service-rules` and `/v1/service-rule-templates`.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    part::ComponentType,
    rule::{IntervalSource, Intervals},
    service::ServiceKind,
    timestamp::Timestamp,
};
use serde::Deserialize;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::{
    options,
    store::{self, Filter, NewRule, ServiceRule},
    templates::{self, RuleTemplate},
};
use crate::{
    AppState,
    auth::CurrentUser,
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::Page,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_rules, create_rule))
        .routes(routes!(create_rules))
        .routes(routes!(get_rule, update_rule, delete_rule))
        .routes(routes!(list_templates))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct RuleFilter {
    /// Only rules of this bike or component.
    component_id: Option<Uuid>,
    /// `true`: only rules that are due; `false`: only those that are not.
    due: Option<bool>,
}

/// List service rules with their state.
///
/// Most urgent first (highest `progress`). A user has few rules, so the
/// list is always a single page.
#[utoipa::path(
    get,
    path = "/service-rules",
    tag = "service-rules",
    params(RuleFilter),
    responses(
        (status = 200, description = "Rules, most urgent first", body = Page<ServiceRule>),
        (status = 422, description = "`invalid_query`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_rules(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<RuleFilter>,
) -> Result<Json<Page<ServiceRule>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let now = OffsetDateTime::now_utc();
    let mut rows = store::load(&mut db, Filter::User(auth.user_id)).await?;
    rows.retain(|r| filter.component_id.is_none_or(|c| r.component_id == c));
    let components: Vec<Uuid> = rows.iter().map(|r| r.component_id).collect();
    let mut offered = options::offered(&mut db, &components).await?;
    let mut rules: Vec<ServiceRule> = rows
        .into_iter()
        .map(|r| r.into_rule(now, &mut offered))
        .filter(|r| filter.due.is_none_or(|due| r.status.due == due))
        .collect();
    rules.sort_by(|a, b| {
        b.status
            .progress
            .total_cmp(&a.status.progress)
            .then(a.id.cmp(&b.id))
    });
    Ok(Json(Page::single(rules)))
}

/// What a new rule says, whatever component it is for.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct RuleFields {
    /// Start from a template (see `/v1/service-rule-templates`) of the
    /// component's type: it supplies `kind` and the intervals where the
    /// request leaves them out.
    #[serde(default)]
    #[schema(example = "chain_wax")]
    template: Option<String>,
    /// The service kind that resets the rule. Required without a template
    /// (`422 no_kind`).
    #[serde(default)]
    kind: Option<ServiceKind>,
    /// Metres.
    #[serde(default)]
    #[schema(example = 500_000, minimum = 1)]
    interval_distance: Option<i64>,
    /// Seconds.
    #[serde(default)]
    #[schema(minimum = 1)]
    interval_moving_time: Option<i32>,
    #[serde(default)]
    #[schema(minimum = 1)]
    interval_days: Option<i32>,
    /// Take the intervals of `manufacturer` or `partcycle` instead of
    /// sending any. Default with a template: the one it suggests.
    #[serde(default)]
    interval_source: Option<IntervalSource>,
    /// Send a reminder when due. Default `true`.
    #[serde(default)]
    notify: Option<bool>,
    /// Count from here until the first service of this kind. Default:
    /// everything the part has been through, with what it had ridden before.
    #[serde(default)]
    starts_at: Option<Timestamp>,
}

impl RuleFields {
    pub(crate) fn on(self, component_id: Uuid) -> NewRule {
        NewRule {
            component_id,
            template: self.template,
            kind: self.kind,
            intervals: Intervals {
                distance: self.interval_distance,
                moving_time: self.interval_moving_time,
                days: self.interval_days,
            },
            interval_source: self.interval_source,
            notify: self.notify.unwrap_or(true),
            starts_at: self.starts_at.map(|t| t.0),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateRule {
    /// The bike or component.
    component_id: Uuid,
    #[serde(flatten)]
    fields: RuleFields,
}

/// Create a service rule.
///
/// At least one interval is needed; the rule is due at whichever is reached
/// first. One rule per component and kind. With `template`, intervals sent
/// in the request replace all of the template's and are the user's own
/// (`interval_source` `own`).
#[utoipa::path(
    post,
    path = "/service-rules",
    tag = "service-rules",
    request_body = CreateRule,
    responses(
        (status = 201, description = "Created", body = ServiceRule),
        (status = 409, description = "`rule_exists`: the component already has a rule of this kind", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed: `unknown_component`, `no_kind`, `kind_not_allowed` (see `service_kinds` of the component types), `no_interval`, `invalid_interval`, `unit_interval_missing` (no interval in the kind's push-back unit), `source_without_interval` (the source has none for this kind and part), `intervals_not_own` (intervals sent with another source than `own`), `unknown_template`, `template_mismatch`, `not_serviceable` (the part takes no rules, e.g. a rigid fork)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateRule>,
) -> Result<(StatusCode, Json<ServiceRule>), ApiError> {
    let new = req.fields.on(req.component_id);
    let mut tx = state.db.begin().await?;
    let id = store::create(&mut tx, auth.user_id, &new).await?;
    let rule = store::load_one(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(rule)))
}

/// How many rules one request may create: a bike has about a dozen.
const MAX_RULES: usize = 50;

#[derive(Debug, Deserialize, ToSchema)]
struct CreateRules {
    #[schema(min_items = 1, max_items = 50)]
    rules: Vec<CreateRule>,
}

/// Create several service rules, all or none.
///
/// Each is like the body of `POST /v1/service-rules`. The first one that is
/// refused gives the error.
#[utoipa::path(
    post,
    path = "/service-rules/batch",
    tag = "service-rules",
    request_body = CreateRules,
    responses(
        (status = 201, description = "Created, in the order sent", body = Page<ServiceRule>),
        (status = 409, description = "`rule_exists`: a component already has a rule of this kind, or two of them are the same", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_rules` (none, or more than 50), or as for a single rule", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_rules(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateRules>,
) -> Result<(StatusCode, Json<Page<ServiceRule>>), ApiError> {
    if !(1..=MAX_RULES).contains(&req.rules.len()) {
        return Err(ApiError::invalid("invalid_rules"));
    }
    let mut tx = state.db.begin().await?;
    let mut created = Vec::with_capacity(req.rules.len());
    for rule in req.rules {
        let new = rule.fields.on(rule.component_id);
        let id = store::create(&mut tx, auth.user_id, &new).await?;
        created.push(store::load_one(&mut tx, auth.user_id, id).await?);
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Page::single(created))))
}

/// Get a service rule with its state.
#[utoipa::path(
    get,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 200, description = "The rule", body = ServiceRule),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<ServiceRule>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load_one(&mut db, auth.user_id, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateRule {
    kind: Option<ServiceKind>,
    /// Switch to the intervals this source offers now (see `options`). The
    /// user's own are kept to switch back to.
    interval_source: Option<IntervalSource>,
    /// Changing an interval makes the rule's intervals the user's own.
    /// `null` removes the interval; at least one must remain.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i64>)]
    interval_distance: Option<Option<i64>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i32>)]
    interval_moving_time: Option<Option<i32>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<i32>)]
    interval_days: Option<Option<i32>>,
    notify: Option<bool>,
    /// `null`: count everything the part has been through.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    starts_at: Option<Option<Timestamp>>,
}

/// Update a service rule (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    request_body = UpdateRule,
    responses(
        (status = 200, description = "Updated", body = ServiceRule),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`rule_exists`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`kind_not_allowed`, `no_interval`, `invalid_interval`, `unit_interval_missing`, `source_without_interval` or `intervals_not_own`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateRule>,
) -> Result<Json<ServiceRule>, ApiError> {
    let mut tx = state.db.begin().await?;
    let stored = store::load_for_update(&mut tx, auth.user_id, id).await?;
    if let Some(kind) = req.kind {
        kind.check_allowed(&stored.part)
            .map_err(ApiError::violation)?;
    }
    let kind = req.kind.unwrap_or(stored.kind);
    let edited = (req.interval_distance.is_some()
        || req.interval_moving_time.is_some()
        || req.interval_days.is_some())
    .then(|| Intervals {
        distance: req.interval_distance.unwrap_or(stored.interval_distance),
        moving_time: req
            .interval_moving_time
            .unwrap_or(stored.interval_moving_time),
        days: req.interval_days.unwrap_or(stored.interval_days),
    });
    let choice = store::choose(&mut tx, &stored, kind, req.interval_source, edited).await?;
    store::update(
        &mut tx,
        id,
        kind,
        choice,
        req.notify.unwrap_or(stored.notify),
        req.starts_at.map_or(stored.starts_at, |at| at.map(|t| t.0)),
    )
    .await?;
    let rule = store::load_one(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(rule))
}

/// Delete a service rule. Recorded services stay.
#[utoipa::path(
    delete,
    path = "/service-rules/{id}",
    tag = "service-rules",
    params(("id" = Uuid, Path, description = "Rule id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_rule(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TemplateFilter {
    /// Only templates for this component type, e.g. `chain`.
    component_type: Option<ComponentType>,
    /// Only templates for this bike or component, with the intervals its
    /// catalog entries give (see `based_on`).
    component_id: Option<Uuid>,
}

/// List suggested service rules.
///
/// Clients offer these when a component is added; nothing is created until
/// the user adopts one with `POST /v1/service-rules` and `template`. A small
/// fixed list, always on one page.
#[utoipa::path(
    get,
    path = "/service-rule-templates",
    tag = "service-rules",
    params(TemplateFilter),
    responses(
        (status = 200, description = "Templates by component type", body = Page<RuleTemplate>),
        (status = 422, description = "`invalid_query` or `unknown_component`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_templates(
    State(state): State<AppState>,
    auth: CurrentUser,
    QueryParams(filter): QueryParams<TemplateFilter>,
) -> Result<Json<Page<RuleTemplate>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let found = match filter.component_id {
        None => templates::load(&mut db, filter.component_type).await?,
        Some(id) => {
            let part = store::owned_part(&mut db, auth.user_id, id).await?;
            templates::for_component(&mut db, id)
                .await?
                .into_iter()
                .filter(|_| part.serviceable())
                .filter(|t| filter.component_type.is_none_or(|c| t.component_type == c))
                .collect()
        }
    };
    Ok(Json(Page::single(found)))
}
