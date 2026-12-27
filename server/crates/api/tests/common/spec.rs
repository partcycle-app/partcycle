//! Checks replies against the OpenAPI description: whatever it calls required
//! has to be there.

use std::sync::LazyLock;

use axum::http::{Method, StatusCode};
use serde_json::Value;

static SPEC: LazyLock<Value> =
    LazyLock::new(|| serde_json::to_value(api::openapi::spec()).unwrap());

/// Panics if a successful reply lacks a property its description requires.
/// Paths and statuses that are not described are left to other tests.
pub fn assert_complete(method: &Method, path: &str, status: StatusCode, body: &Value) {
    if !status.is_success() {
        return;
    }
    let paths = SPEC["paths"].as_object().unwrap();
    // `/bikes/default` before `/bikes/{id}`.
    let Some((_, item)) = paths
        .iter()
        .filter(|(template, _)| matches(template, path))
        .min_by_key(|(template, _)| template.matches('{').count())
    else {
        return;
    };
    let op = &item[method.as_str().to_lowercase()];
    let schema = &op["responses"][status.as_str()]["content"]["application/json"]["schema"];
    if let Some(missing) = missing(schema, body) {
        panic!("{method} {path} answers without `{missing}`, which docs/openapi.json requires");
    }
}

fn matches(template: &str, path: &str) -> bool {
    let (template, path) = (template.split('/'), path.split('/'));
    template.clone().count() == path.clone().count()
        && template
            .zip(path)
            .all(|(want, is)| want.starts_with('{') || want == is)
}

/// Where the first required property that `value` lacks would be.
fn missing(schema: &Value, value: &Value) -> Option<String> {
    if let Some(reference) = schema["$ref"].as_str() {
        let name = reference.rsplit('/').next().unwrap();
        return missing(&SPEC["components"]["schemas"][name], value);
    }
    if let Some(all) = schema["allOf"].as_array() {
        return all.iter().find_map(|part| missing(part, value));
    }
    if let Some(one) = schema["oneOf"].as_array() {
        if value.is_null() {
            return None;
        }
        // One that fits is enough.
        let lacks: Vec<_> = one
            .iter()
            .filter(|variant| variant["type"] != "null")
            .map(|variant| missing(variant, value))
            .collect();
        return if lacks.contains(&None) {
            None
        } else {
            lacks.into_iter().flatten().next()
        };
    }
    if let Some(items) = value.as_array() {
        return items
            .iter()
            .enumerate()
            .find_map(|(i, item)| Some(format!("{i}.{}", missing(&schema["items"], item)?)));
    }
    let object = value.as_object()?;
    let required = schema["required"].as_array().into_iter().flatten();
    if let Some(name) = required
        .filter_map(Value::as_str)
        .find(|name| !object.contains_key(*name))
    {
        return Some(name.to_owned());
    }
    object.iter().find_map(|(name, value)| {
        let inner = missing(&schema["properties"][name], value)?;
        Some(format!("{name}.{inner}"))
    })
}
