//! OpenAPI 3.1 description of the HTTP API.
//!
//! Generated from the handler annotations (`#[utoipa::path]`) and the route
//! table, so it cannot drift from the implementation. The checked-in copy at
//! `docs/openapi.json` is compared against it in the test suite; regenerate it
//! with `UPDATE_OPENAPI=1 cargo test --test openapi`.

use std::collections::HashSet;

use utoipa::{
    Modify, OpenApi, ToSchema,
    openapi::{
        Components, Content, Ref, RefOr, Response, Schema, SecurityRequirement,
        path::Operation,
        schema::ArrayItems,
        security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
    },
};

use crate::{auth::cookie_name, error::Problem};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "PartCycle API",
        description = "Track bike components, their usage and wear. \
                       Conventions: see docs/api.md in the repository.",
        license(name = "AGPL-3.0-only", identifier = "AGPL-3.0-only"),
    ),
    components(schemas(Problem)),
    tags(
        (name = "auth", description = "Login with an email code, sessions and the current user"),
        (name = "component-types", description = "Kinds of components and the slots they offer"),
        (name = "catalog", description = "Shared parts catalog: models, generic parts, interface standards and maker service intervals"),
        (name = "bikes", description = "Bikes with their mounted components and usage"),
        (name = "components", description = "Parts such as chains, wheels, tyres or bearings, with usage"),
        (name = "mounts", description = "Which component hung where and when: history, moves and replacements"),
        (name = "services", description = "Maintenance done on bikes and components, such as waxing a chain"),
        (name = "service-rules", description = "Recurring maintenance with reminders, due at a distance, moving time or number of days"),
        (name = "measurements", description = "Measured wear, such as chain elongation or tread depth"),
        (name = "activities", description = "Rides as slim summaries: entered by hand or imported, assigned to a bike"),
        (name = "strava-imports", description = "One-off import of a Strava bulk export, with bike mapping"),
        (name = "notifications", description = "Notifications sent to the user: remind me later"),
        (name = "notification-settings", description = "Which channels (email, later push) the user gets each kind of notification on"),
        (name = "integrations", description = "Linking accounts at other services (Intervals.icu) that rides come from automatically"),
        (name = "client-errors", description = "Errors that happened in the web app, for the server's log"),
    ),
)]
pub struct ApiDoc;

/// Bearer token for apps, session cookie for the web. Required everywhere
/// unless an operation opts out with `security(())`.
struct Security;

impl Modify for Security {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Components::new);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
        components.add_security_scheme(
            "cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(cookie_name(true)))),
        );
        openapi.security = Some(vec![
            SecurityRequirement::new("bearer", Vec::<String>::new()),
            SecurityRequirement::new("cookie", Vec::<String>::new()),
        ]);
    }
}

/// Adds the responses every operation shares: `401` where a session is
/// required and a `default` problem response for everything else.
struct ProblemResponses;

fn problem(description: &str) -> Response {
    let mut res = Response::new(description);
    res.content.insert(
        "application/problem+json".to_owned(),
        Content::new(Some(Ref::from_schema_name("Problem"))).into(),
    );
    res
}

/// Public operations declare `security(())`, i.e. a single empty requirement.
fn is_public(op: &Operation) -> bool {
    op.security.as_ref().is_some_and(|reqs| {
        reqs.iter()
            .all(|r| serde_json::to_value(r).is_ok_and(|v| v == serde_json::json!({})))
    })
}

impl Modify for ProblemResponses {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        for item in openapi.paths.paths.values_mut() {
            let ops = [
                &mut item.get,
                &mut item.put,
                &mut item.post,
                &mut item.delete,
                &mut item.patch,
            ];
            for op in ops.into_iter().flatten() {
                let public = is_public(op);
                let responses = &mut op.responses.responses;
                if !public {
                    responses
                        .entry("401".to_owned())
                        .or_insert_with(|| problem("Missing or invalid session").into());
                }
                responses.entry("default".to_owned()).or_insert_with(|| {
                    problem("Any other error, as problem details (RFC 9457)").into()
                });
            }
        }
    }
}

/// Marks every property of a response as required. The API always sends all
/// of them, `null` if there is no value, but the derive takes an `Option` for
/// a property that may be missing. What requests consist of stays as it is.
struct RequiredInResponses;

/// The schemas directly inside `schema`.
fn children(schema: &mut Schema) -> Vec<&mut RefOr<Schema>> {
    match schema {
        Schema::Object(object) => object.properties.values_mut().collect(),
        Schema::Array(array) => match &mut array.items {
            ArrayItems::RefOrSchema(items) => vec![&mut **items],
            ArrayItems::False => Vec::new(),
        },
        Schema::OneOf(one_of) => one_of.items.iter_mut().collect(),
        Schema::AllOf(all_of) => all_of.items.iter_mut().collect(),
        Schema::AnyOf(any_of) => any_of.items.iter_mut().collect(),
        _ => Vec::new(),
    }
}

/// Collects the names of the components `schema` refers to.
fn collect_refs(schema: &mut RefOr<Schema>, names: &mut Vec<String>) {
    match schema {
        RefOr::Ref(reference) => {
            names.extend(reference.ref_location.rsplit('/').next().map(str::to_owned));
        }
        RefOr::T(schema) => {
            for child in children(schema) {
                collect_refs(child, names);
            }
        }
    }
}

fn require_all(schema: &mut RefOr<Schema>) {
    let RefOr::T(schema) = schema else { return };
    if let Schema::Object(object) = schema {
        object.required = object.properties.keys().cloned().collect();
    }
    for child in children(schema) {
        require_all(child);
    }
}

impl Modify for RequiredInResponses {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let Some(components) = &mut openapi.components else {
            return;
        };
        let mut pending = Vec::new();
        for item in openapi.paths.paths.values_mut() {
            let ops = [&mut item.put, &mut item.post, &mut item.patch];
            for body in ops
                .into_iter()
                .flatten()
                .filter_map(|op| op.request_body.as_mut())
            {
                let RefOr::T(body) = body else { continue };
                for content in body.content.values_mut() {
                    if let RefOr::T(content) = content
                        && let Some(schema) = &mut content.schema
                    {
                        collect_refs(schema, &mut pending);
                    }
                }
            }
        }
        // Errors leave out what they don't have, see `Problem`.
        let mut skipped = HashSet::from([Problem::name().into_owned()]);
        while let Some(name) = pending.pop() {
            if let Some(schema) = components.schemas.get_mut(&name)
                && skipped.insert(name)
            {
                collect_refs(schema, &mut pending);
            }
        }
        for (name, schema) in &mut components.schemas {
            if !skipped.contains(name) {
                require_all(schema);
            }
        }
    }
}

/// Adds what applies to every operation. Runs after all routes are
/// registered, since `OpenApiRouter` adds paths after the derive's modifiers.
pub fn finish(openapi: &mut utoipa::openapi::OpenApi) {
    Security.modify(openapi);
    ProblemResponses.modify(openapi);
    RequiredInResponses.modify(openapi);
}

/// The complete description, including every route.
pub fn spec() -> utoipa::openapi::OpenApi {
    let mut openapi = crate::routes::api_router().into_openapi();
    finish(&mut openapi);
    openapi
}
