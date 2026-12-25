//! The checked-in OpenAPI description must match the one generated from the code.
//!
//! Regenerate with `UPDATE_OPENAPI=1 cargo test --test openapi`.

#![allow(
    clippy::unwrap_used,
    reason = "tests and their helpers fail by panicking"
)]

use std::path::PathBuf;

#[test]
fn checked_in_openapi_is_current() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/openapi.json");
    let generated = api::openapi::spec().to_pretty_json().unwrap() + "\n";

    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        std::fs::write(&path, &generated).unwrap();
        return;
    }

    let checked_in = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        checked_in == generated,
        "docs/openapi.json is out of date, run `UPDATE_OPENAPI=1 cargo test --test openapi` in server/"
    );
}

#[test]
fn every_operation_has_an_id_and_a_tag() {
    let spec = serde_json::to_value(api::openapi::spec()).unwrap();
    for (path, item) in spec["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            assert!(op["operationId"].is_string(), "{method} {path}");
            assert!(
                op["tags"].as_array().is_some_and(|t| !t.is_empty()),
                "{method} {path}"
            );
            assert!(path.starts_with("/v1/"), "{path}");
        }
    }
}
