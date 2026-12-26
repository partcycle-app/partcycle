//! `/v1/mounts` and the mount actions on `/v1/components/{id}`.

use axum::{Json, extract::State, http::StatusCode};
use domain::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use super::store::{self, Mount, Planned};
use crate::{
    AppState,
    auth::CurrentUser,
    components::store::{self as components, Component},
    error::{ApiError, IdPath, JsonBody, Problem, QueryParams},
    fields::nullable,
    pagination::{Page, PageParams, parse_time_id, time_id_key},
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(create_mount))
        .routes(routes!(get_mount, update_mount, delete_mount))
        .routes(routes!(list_component_mounts))
        .routes(routes!(mount_component))
        .routes(routes!(unmount_component))
        .routes(routes!(replace_component))
        .routes(routes!(disassemble_component))
}

#[derive(Debug, Deserialize, ToSchema)]
struct CreateMount {
    component_id: Uuid,
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type
    /// (see `/v1/component-types`). Omit if the place is not known, which is
    /// allowed for an ended mount directly on a bike.
    #[serde(default)]
    #[schema(example = "chain")]
    slot: Option<String>,
    mounted_at: Timestamp,
    /// Omit for a mount that is still in place.
    #[serde(default)]
    unmounted_at: Option<Timestamp>,
}

const MOUNT_ERRORS: &str = "Mount rejected: `unknown_parent`, `invalid_slot` (no such slot on the parent, or not on this bike type, or none given), `slot_type_mismatch`, `invalid_interval` or `bike_not_mountable` (422)";

/// Record a mount.
///
/// Mainly for entering history. For the current state, the actions
/// `mount`, `unmount` and `replace` on a component are simpler.
#[utoipa::path(
    post,
    path = "/mounts",
    tag = "mounts",
    request_body = CreateMount,
    responses(
        (status = 201, description = "Created", body = Mount),
        (status = 409, description = "`mount_overlap`, `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = MOUNT_ERRORS, body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn create_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    JsonBody(req): JsonBody<CreateMount>,
) -> Result<(StatusCode, Json<Mount>), ApiError> {
    let mut tx = state.db.begin().await?;
    let plan = Planned {
        child: req.component_id,
        parent: req.parent_id,
        slot: req.slot,
        from: req.mounted_at.0,
        until: req.unmounted_at.map(|t| t.0),
    };
    let mount = store::insert(&mut tx, auth.user_id, plan)
        .await
        .map_err(|err| {
            // The component comes from the body here, so a miss is a validation error.
            match err {
                ApiError::Client { status, .. } if status == StatusCode::NOT_FOUND => {
                    ApiError::invalid("unknown_component")
                }
                other => other,
            }
        })?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(mount)))
}

/// Get a mount.
#[utoipa::path(
    get,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    responses(
        (status = 200, description = "The mount", body = Mount),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn get_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<Json<Mount>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(store::load(&mut db, auth.user_id, id, false).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UpdateMount {
    slot: Option<String>,
    mounted_at: Option<Timestamp>,
    /// `null` reopens the mount.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    unmounted_at: Option<Option<Timestamp>>,
    /// Since when the part was on the bike before `mounted_at` already, e.g. a
    /// cassette that is older than its wheel; `null` if it was not. Recorded
    /// as a mount of its own, directly on the bike and without a slot, which
    /// ends where this one begins. Absent: that time ends at a corrected
    /// `mounted_at`, and is gone if it began later.
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Timestamp>)]
    on_bike_since: Option<Option<Timestamp>>,
    /// For a corrected `mounted_at`: the part this one replaced (same place,
    /// off at the moment this one went on) also comes off at the new time.
    #[serde(default)]
    move_replaced: bool,
    /// For a corrected `mounted_at`: the parts on this one that went on at the
    /// same moment (they came with it, e.g. the tyre with the wheel) move to
    /// the new time too. Those that were elsewhere then stay as they are, and
    /// those with an `on_bike_since` keep it.
    #[serde(default)]
    move_parts: bool,
}

/// Correct a mount (JSON merge patch).
#[utoipa::path(
    patch,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    request_body = UpdateMount,
    responses(
        (status = 200, description = "Updated", body = Mount),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`mount_overlap`, `slot_occupied` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_slot`, `slot_type_mismatch`, `invalid_interval` or `not_on_bike` (`on_bike_since` on a parent in stock)", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn update_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UpdateMount>,
) -> Result<Json<Mount>, ApiError> {
    let mut tx = state.db.begin().await?;
    let stored = store::load(&mut tx, auth.user_id, id, true).await?;
    let plan = Planned {
        child: stored.component_id,
        parent: stored.parent_id,
        slot: req.slot.or(stored.slot),
        from: req.mounted_at.unwrap_or(stored.mounted_at).0,
        until: req.unmounted_at.unwrap_or(stored.unmounted_at).map(|t| t.0),
    };
    let mut earlier = store::take_earlier(&mut tx, &[id]).await?.pop();
    if req.move_replaced {
        store::update_with_replaced(&mut tx, auth.user_id, id, &plan, stored.mounted_at.0).await?;
    } else {
        store::update(&mut tx, auth.user_id, id, &plan).await?;
    }
    let since = match req.on_bike_since {
        Some(Some(since)) if since.0 >= plan.from => {
            return Err(ApiError::invalid("invalid_interval"));
        }
        Some(since) => since.map(|t| t.0),
        None => earlier.as_ref().map(|e| e.since),
    };
    if let Some(since) = since.filter(|since| *since < plan.from) {
        if let Some(earlier) = &mut earlier {
            earlier.since = since;
            store::put_earlier(&mut tx, auth.user_id, earlier, plan.from).await?;
        } else {
            store::insert_earlier(&mut tx, auth.user_id, &plan, since).await?;
        }
    }
    if req.move_parts {
        let was = stored.mounted_at.0;
        store::move_parts(&mut tx, auth.user_id, plan.child, was, plan.from).await?;
    }
    let mount = store::load(&mut tx, auth.user_id, id, false).await?;
    tx.commit().await?;
    Ok(Json(mount))
}

/// Delete a mount, e.g. one entered by mistake.
#[utoipa::path(
    delete,
    path = "/mounts/{id}",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Mount id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn delete_mount(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.db, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Mount history of a component.
#[utoipa::path(
    get,
    path = "/components/{id}/mounts",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id"), PageParams),
    responses(
        (status = 200, description = "Mounts, newest first", body = Page<Mount>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_query` or `invalid_cursor`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn list_component_mounts(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    QueryParams(page): QueryParams<PageParams>,
) -> Result<Json<Page<Mount>>, ApiError> {
    let limit = page.limit()?;
    let after = parse_time_id(&page)?;
    let mut db = state.db.acquire().await?;
    components::check_owned(&mut db, auth.user_id, id).await?;
    let mounts = store::history(&mut db, id, after, i64::from(limit) + 1).await?;
    Ok(Json(Page::new(mounts, limit, |m| {
        time_id_key(m.mounted_at.0, m.id)
    })))
}

#[derive(Debug, Deserialize, ToSchema)]
struct MountComponent {
    /// The bike or component to hang it on.
    parent_id: Uuid,
    /// A slot of the parent's type that takes this component's type
    /// (see `/v1/component-types`).
    #[schema(example = "rear_wheel")]
    slot: String,
    /// When it was mounted.
    at: Timestamp,
}

/// Mount a component from stock.
///
/// The component must not be mounted; to put it on another bike, `unmount`
/// it first (the same `at` is fine). Whatever hangs on it comes along.
#[utoipa::path(
    post,
    path = "/components/{id}/mount",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = MountComponent,
    responses(
        (status = 200, description = "The mounted component", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`already_mounted`, `mount_overlap`, `slot_occupied`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = MOUNT_ERRORS, body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn mount_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<MountComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    store::mount_from_stock(&mut tx, auth.user_id, id, req.parent_id, req.slot, req.at.0).await?;
    let component = components::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

#[derive(Debug, Deserialize, ToSchema)]
struct UnmountComponent {
    /// When it came off.
    at: Timestamp,
}

/// Take a component off its parent.
#[utoipa::path(
    post,
    path = "/components/{id}/unmount",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component id")),
    request_body = UnmountComponent,
    responses(
        (status = 200, description = "The unmounted component", body = Component),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_mounted`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_interval`: `at` is not after the mount began", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn unmount_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<UnmountComponent>,
) -> Result<Json<Component>, ApiError> {
    let mut tx = state.db.begin().await?;
    store::unmount(&mut tx, auth.user_id, id, req.at.0).await?;
    let component = components::load(&mut tx, auth.user_id, id).await?;
    tx.commit().await?;
    Ok(Json(component))
}

#[derive(Debug, Deserialize, ToSchema)]
struct ReplaceComponent {
    /// A component of the same type from stock (not mounted) that takes the place.
    replacement_id: Uuid,
    /// When the swap happened.
    at: Timestamp,
    /// Also retire the replaced component at `at`, e.g. a worn-out chain.
    #[serde(default)]
    retire: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct Replacement {
    /// The component that came off.
    replaced: Component,
    /// The component now in its place.
    replacement: Component,
}

/// Replace a component with another one in the same place.
///
/// Unmounts this component and mounts the replacement on the same parent and
/// slot at `at`, in one transaction. Use it for swapping worn parts and for
/// rotating chains.
#[utoipa::path(
    post,
    path = "/components/{id}/replace",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component to replace")),
    request_body = ReplaceComponent,
    responses(
        (status = 200, description = "Both components after the swap", body = Replacement),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "`not_mounted`, `already_mounted` (replacement), `mount_overlap`, `mount_cycle` or `component_retired`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`unknown_replacement`, `type_mismatch` or `invalid_interval`", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn replace_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<ReplaceComponent>,
) -> Result<Json<Replacement>, ApiError> {
    let mut tx = state.db.begin().await?;
    store::replace(
        &mut tx,
        auth.user_id,
        id,
        req.replacement_id,
        req.at.0,
        req.retire,
    )
    .await?;
    let replaced = components::load(&mut tx, auth.user_id, id).await?;
    let replacement = components::load(&mut tx, auth.user_id, req.replacement_id).await?;
    tx.commit().await?;
    Ok(Json(Replacement {
        replaced,
        replacement,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
struct DisassembleComponent {
    /// When it was taken apart.
    at: Timestamp,
}

/// Take a component apart.
///
/// Unmounts everything that hangs on it, at any depth, at `at`. The component
/// itself stays where it is. Works on bikes too, e.g. to strip a frame.
#[utoipa::path(
    post,
    path = "/components/{id}/disassemble",
    tag = "mounts",
    params(("id" = Uuid, Path, description = "Component or bike id")),
    request_body = DisassembleComponent,
    responses(
        (status = 200, description = "The parts that came off, now in stock", body = Page<Component>),
        (status = 404, description = "`not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`invalid_interval`: `at` is not after a part was mounted", body = Problem, content_type = "application/problem+json"),
    ),
)]
async fn disassemble_component(
    State(state): State<AppState>,
    auth: CurrentUser,
    IdPath(id): IdPath,
    JsonBody(req): JsonBody<DisassembleComponent>,
) -> Result<Json<Page<Component>>, ApiError> {
    let mut tx = state.db.begin().await?;
    let parts = store::disassemble(&mut tx, auth.user_id, id, req.at.0).await?;
    let mut off = Vec::with_capacity(parts.len());
    for part in parts {
        off.push(components::load(&mut tx, auth.user_id, part).await?);
    }
    tx.commit().await?;
    Ok(Json(Page::single(off)))
}
