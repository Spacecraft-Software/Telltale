// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rendering a command's `data` object in the resolved format.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::diag::{AppError, exit, timestamp};
use crate::profile::{Format, Profile};

/// Version of the `session get` JSON contract (TLT-SRS-041).
pub const SCHEMA_VERSION: &str = "1";

/// The `metadata` half of the envelope (CLI Standard §6).
#[derive(Debug, Serialize)]
pub struct Metadata<'a> {
    pub tool: &'static str,
    pub version: &'static str,
    pub command: &'a str,
    pub timestamp: String,
    pub schema_version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_agent: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maintainer: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<&'static str>,
}

impl<'a> Metadata<'a> {
    pub fn new(command: &'a str, profile: &Profile) -> Self {
        Self {
            tool: "telltale",
            version: env!("CARGO_PKG_VERSION"),
            command,
            timestamp: timestamp(),
            schema_version: SCHEMA_VERSION,
            tool_agent: profile.tool_agent,
            maintainer: None,
            website: None,
        }
    }
}

#[derive(Debug, Serialize)]
struct Envelope<'a> {
    metadata: Metadata<'a>,
    data: &'a Value,
}

/// Keeps only the `fields` keys of `data` (TLT-SRS-057).
///
/// # Errors
///
/// Returns `INVALID_ARGUMENT` naming the first unknown field.
pub fn select_fields(
    data: Value,
    fields: Option<&[String]>,
    command: &str,
    schema_hint: &str,
) -> Result<Value, AppError> {
    let Some(fields) = fields else {
        return Ok(data);
    };
    let Value::Object(mut map) = data else {
        return Ok(data);
    };
    let mut selected = Map::new();
    for field in fields {
        let field = field.trim();
        match map.remove(field) {
            Some(value) => {
                selected.insert(field.to_owned(), value);
            }
            None if selected.contains_key(field) => {}
            None => {
                return Err(AppError::new(
                    "INVALID_ARGUMENT",
                    exit::USAGE_ERROR,
                    format!("unknown field `{field}` in --fields"),
                    schema_hint,
                    command,
                ));
            }
        }
    }
    Ok(Value::Object(selected))
}

/// Renders `data` (wrapped in the envelope where the format has one).
///
/// # Errors
///
/// Returns `INTERNAL_ERROR` if serialization fails.
pub fn render(data: &Value, metadata: Metadata<'_>, profile: &Profile) -> Result<String, AppError> {
    let command = metadata.command.to_owned();
    let internal = |e: &dyn std::fmt::Display| {
        AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("could not serialize output: {e}"),
            "telltale describe --json",
            &command,
        )
    };
    let envelope = Envelope { metadata, data };
    let text = match profile.format {
        Format::Human => human(data, if profile.print0 { '\0' } else { '\n' }),
        Format::Json if profile.pretty => {
            serde_json::to_string_pretty(&envelope).map_err(|e| internal(&e))? + "\n"
        }
        Format::Json => serde_json::to_string(&envelope).map_err(|e| internal(&e))? + "\n",
        Format::Jsonl => serde_json::to_string(data).map_err(|e| internal(&e))? + "\n",
        Format::Yaml => serde_norway::to_string(&envelope).map_err(|e| internal(&e))?,
        Format::Csv => csv(data),
    };
    Ok(text)
}

/// `field: value` lines, one per scalar, nested values as dotted paths
/// (TLT-SRS-042). An array element with a `name` field is addressed by that
/// name, so `sources` renders as `source.wayland_socket: reachable`.
pub fn human(data: &Value, terminator: char) -> String {
    let mut lines = Vec::new();
    flatten("", data, &mut lines);
    let mut out = String::new();
    for (key, value) in lines {
        out.push_str(&key);
        out.push_str(": ");
        out.push_str(&value);
        out.push(terminator);
    }
    out
}

fn flatten(prefix: &str, value: &Value, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                flatten(&join(prefix, key), value, out);
            }
        }
        Value::Array(items) => {
            let singular = prefix.strip_suffix('s').unwrap_or(prefix);
            for (index, item) in items.iter().enumerate() {
                match item.get("name").and_then(Value::as_str) {
                    Some(name) => {
                        let path = join(singular, name);
                        if let Value::Object(map) = item {
                            for (key, value) in map {
                                match key.as_str() {
                                    "name" => {}
                                    "value" => out.push((path.clone(), scalar(value))),
                                    _ => flatten(&join(&path, key), value, out),
                                }
                            }
                        }
                    }
                    None => flatten(&join(prefix, &index.to_string()), item, out),
                }
            }
        }
        other => out.push((prefix.to_owned(), scalar(other))),
    }
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    }
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(s) => s.replace(['\n', '\r', '\0'], " "),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A header row and one row (RFC 4180). Nested values become JSON text.
fn csv(data: &Value) -> String {
    let Value::Object(map) = data else {
        return format!("value\r\n{}\r\n", quote(&scalar(data)));
    };
    let header: Vec<String> = map.keys().map(|k| quote(k)).collect();
    let row: Vec<String> = map
        .values()
        .map(|v| match v {
            Value::Object(_) | Value::Array(_) => quote(&v.to_string()),
            other => quote(&scalar(other)),
        })
        .collect();
    format!("{}\r\n{}\r\n", header.join(","), row.join(","))
}

fn quote(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn human_flattens_sources_by_name() {
        let data = json!({
            "state": "wayland",
            "conflict": false,
            "sources": [
                {"name": "wayland_socket", "value": "reachable"},
                {"name": "x_server", "value": "not_probed", "detail": "why"},
                {"name": "xdg_session_type", "value": "x11", "disagrees": true}
            ]
        });
        assert_eq!(
            human(&data, '\n'),
            "state: wayland\nconflict: false\nsource.wayland_socket: reachable\n\
             source.x_server: not_probed\nsource.x_server.detail: why\n\
             source.xdg_session_type: x11\nsource.xdg_session_type.disagrees: true\n"
        );
    }

    #[test]
    fn human_never_breaks_lines_inside_values() {
        assert_eq!(human(&json!({"a": "x\ny"}), '\n'), "a: x y\n");
    }

    #[test]
    fn csv_quotes_and_nests() {
        let data = json!({"state": "x11", "note": "a,b", "list": [1]});
        assert_eq!(csv(&data), "state,note,list\r\nx11,\"a,b\",[1]\r\n");
    }

    #[test]
    fn fields_select_in_order_and_reject_unknown() {
        let data = json!({"state": "x11", "conflict": false, "desktop": "kde"});
        let fields = vec!["desktop".to_owned(), "state".to_owned()];
        let picked = select_fields(data.clone(), Some(&fields), "c", "h").unwrap();
        assert_eq!(picked, json!({"desktop": "kde", "state": "x11"}));
        let bad = vec!["nope".to_owned()];
        let error = select_fields(data, Some(&bad), "c", "h").unwrap_err();
        assert_eq!((error.code(), error.exit_code()), ("INVALID_ARGUMENT", 2));
    }
}
