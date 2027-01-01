//! Creating a part: `POST /v1/components`.
//!
//! Here and not with the other endpoints of [`crate::components`], as a new
//! part can bring its service rules along, and components know nothing of
//! maintenance.

use axum::{Json, extract::State, http::StatusCode};
use domain::{
    part::{ComponentType, Subtype},
    timestamp::Timestamp,
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::rules::{MAX_RULES, RuleFields, store as rules};
use crate::{
    AppState,
    auth::CurrentUser,
    components::{
        fields::{Fields, NewFields},
        mounts::store as mounts,
        store::{self as components, Component},
    },
    error::{ApiError, JsonBody, Problem},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(create_component))
}

/// Where to mount a new component right away.
#[derive(Debug, Deserialize, ToSchema)]
struct InitialMount {
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type.
    #[schema(example = "chain")]
    slot: String,
    mounted_at: Timestamp,
}

/// The component whose place a new one takes.
#[derive(Debug, Deserialize, ToSchema)]
struct Replaces {
    /// A mounted component of the same type.
    component_id: Uuid,
    /// When the swap happened.
    at: Timestamp,
    /// Also retire the replaced component at `at`, e.g. a worn-out chain.
    #[serde(default)]
    retire: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateComponent {
    /// Any type but `bike` (bikes have their own endpoint); `unknown_type`
    /// otherwise.
    #[schema(value_type = ComponentType)]
    r#type: String,
    #[serde(flatten)]
    fields: NewFields,
    /// Model from the parts catalog; must be of the same type.
    #[serde(default)]
    catalog_item_id: Option<Uuid>,
    /// A subtype of the component type (`unknown_subtype` otherwise);
    /// defaults to the catalog entry's.
    #[serde(default)]
    #[schema(value_type = Option<Subtype>)]
    subtype: Option<String>,
    /// Mount the new component in the same step.
    #[serde(default)]
    mount: Option<InitialMount>,
    /// Put the new component in the place of another one in the same step.
    /// Not together with `mount` (`mount_and_replaces`).
    #[serde(default)]
    replaces: Option<Replaces>,
    /// Service rules for the new component, like those of
    /// `POST /v1/service-rules`.
    #[serde(default)]
    #[schema(max_items = 50)]
    rules: Vec<RuleFields>,
}

/// Create a component, optionally with its service rules and mounted right
/// away, all or nothing.
#[utoipa::path(
    post,
    path = "/components",
    tag = "components",
    request_body = CreateComponent,
    responses(
        (status = 201, description = "Created", body = Component),
        (status = 409, description = "Mount rejected: `slot_occupied`, `mount_cycle` or `component_retired`; with `replaces` also `not_mounted` and `mount_overlap`. `rule_exists` for two rules of a kind", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Validation failed, e.g. `unknown_type`, `catalog_item_mismatch`, `unknown_subtype`, `invalid_slot`; with `replaces` `unknown_component`, `type_mismatch`, `invalid_interval`, `mount_and_replaces`; with `rules` `invalid_rules` (more than 50) or as for `POST /v1/service-rules`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateComponent>,
) -> Result<(StatusCode, Json<Component>), ApiError> {
    let fields = Fields::from_new(req.fields)?;
    // Parsed here, not by serde, so an unknown type is `unknown_type` like
    // `bike` rather than a generic `invalid_body`.
    let r#type = ComponentType::parse(&req.r#type)
        .filter(|t| *t != ComponentType::Bike)
        .ok_or(ApiError::invalid("unknown_type"))?;
    if req.mount.is_some() && req.replaces.is_some() {
        return Err(ApiError::invalid("mount_and_replaces"));
    }
    if req.rules.len() > MAX_RULES {
        return Err(ApiError::invalid("invalid_rules"));
    }
    let mut tx = state.db.begin().await?;
    let id = components::create(
        &mut tx,
        auth.user_id,
        r#type,
        &fields,
        req.catalog_item_id,
        req.subtype,
    )
    .await?;
    if let Some(m) = req.mount {
        mounts::mount(
            &mut tx,
            auth.user_id,
            id,
            m.parent_id,
            m.slot,
            m.mounted_at.0,
        )
        .await?;
    }
    if let Some(old) = req.replaces {
        components::part_kind(&mut tx, auth.user_id, old.component_id)
            .await?
            .ok_or(ApiError::invalid("unknown_component"))?;
        mounts::replace(
            &mut tx,
            auth.user_id,
            old.component_id,
            id,
            old.at.0,
            old.retire,
        )
        .await?;
    }
    for rule in req.rules {
        rules::create(&mut tx, auth.user_id, &rule.on(id)).await?;
    }
    let component = components::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(component)))
}
