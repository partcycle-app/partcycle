//! OpenAPI 3.1 description of the HTTP API.
//!
//! Generated from the handler annotations (`#[utoipa::path]`) and the route
//! table, so it cannot drift from the implementation. The checked-in copy at
//! `docs/openapi.json` is compared against it in the test suite; regenerate it
//! with `UPDATE_OPENAPI=1 cargo test --test openapi`.

use utoipa::{
    Modify, OpenApi,
    openapi::{
        Components, Content, Ref, Response, SecurityRequirement,
        path::Operation,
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

/// Adds what applies to every operation. Runs after all routes are
/// registered, since `OpenApiRouter` adds paths after the derive's modifiers.
pub fn finish(openapi: &mut utoipa::openapi::OpenApi) {
    Security.modify(openapi);
    ProblemResponses.modify(openapi);
}

/// The complete description, including every route.
pub fn spec() -> utoipa::openapi::OpenApi {
    let mut openapi = crate::routes::api_router().into_openapi();
    finish(&mut openapi);
    openapi
}
