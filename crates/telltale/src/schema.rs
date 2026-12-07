// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale schema`: JSON Schema Draft 2020-12 for every command
//! (TLT-SRS-048), and LLM tool wrappings (TLT-SRS-049).
//!
//! This module is the single source of the machine contract. The committed
//! `schema/session-get.v1.json` is checked against [`session_get_envelope`]
//! by a test, so the file and the code cannot drift apart.

use serde_json::{Value, json};

use crate::cli::Provider;

const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Every exit code Telltale can return (CLI Standard §4, PRD §5.5).
pub fn exit_codes() -> Value {
    json!({
        "0": "SUCCESS — the command completed; `unknown` is a valid session state",
        "1": "GENERAL_FAILURE — unexpected internal failure (INTERNAL_ERROR)",
        "2": "USAGE_ERROR — invalid flag, argument or field (INVALID_ARGUMENT, MISSING_ARGUMENT)",
        "3": "NOT_FOUND — `schema` was asked for a command that does not exist",
        "5": "CONFLICT — another `tray run` instance owns the session bus name",
        "6": "BUS_UNAVAILABLE — no D-Bus session bus (`tray run`)",
        "7": "NO_TRAY_HOST — no StatusNotifierWatcher appeared before --host-timeout (`tray run`)",
        "134": "Aborted after an internal panic; an INTERNAL_ERROR object precedes it"
    })
}

fn error_codes() -> Value {
    json!([
        "INVALID_ARGUMENT",
        "MISSING_ARGUMENT",
        "NOT_FOUND",
        "INTERNAL_ERROR"
    ])
}

fn diagnostic_codes() -> Value {
    json!({
        "TUI_FALLBACK": "warn — `--format explore` was requested; Telltale has no explorer and prints JSON",
        "OUTPUT_PROFILE": "info (--verbose) — the resolved output format and the rule that chose it",
        "ACCESSIBLE_MODE": "info (--verbose) — the accessible-mode state and the source that decided it",
        "THEME": "info (--verbose) — the resolved Steelbore theme, its base palette and deciding sources",
        "CONFIG_UNREADABLE": "warn — the configuration file could not be read or parsed and is ignored",
        "CONFIG_VALUE": "warn — a configuration value is not recognised and its default applies",
        "NO_TRAY_HOST": "warn (tray run) — no StatusNotifierWatcher yet; the icon appears when a tray host starts",
        "TRAY_HOST_LOST": "warn (tray run) — the tray host went away; the item re-registers when it returns",
        "TRAY_REREGISTER": "info (tray run) — a tray host appeared without the SNI service noticing; the item was restarted to register"
    })
}

/// The `data` object of `session get`.
pub fn session_data() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["state", "decided_by", "conflict", "desktop", "sources"],
        "properties": {
            "state": {
                "type": "string",
                "enum": ["wayland", "wayland_xwayland", "x11", "unknown"],
                "description": "The session's display protocol"
            },
            "decided_by": {
                "type": "string",
                "enum": ["wayland_socket", "x_server", "no_display"],
                "description": "The probe that decided the state"
            },
            "conflict": {
                "type": "boolean",
                "description": "True when logind or XDG_SESSION_TYPE claims a session type that disagrees with the state"
            },
            "desktop": {
                "type": "string",
                "pattern": "^[a-z0-9_-]{1,32}$",
                "description": "Informational desktop slug such as niri, gnome or kde; `unknown` when none is known"
            },
            "wayland_display": { "type": "string", "description": "The WAYLAND_DISPLAY value, when set" },
            "x_display": { "type": "string", "description": "The DISPLAY value, when set" },
            "sources": {
                "type": "array",
                "description": "Every consulted source, probes first",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["name", "value"],
                    "properties": {
                        "name": {
                            "type": "string",
                            "enum": ["wayland_socket", "x_socket", "x_server", "logind_type", "xdg_session_type"]
                        },
                        "value": { "type": "string" },
                        "detail": { "type": "string" },
                        "disagrees": { "type": "boolean", "const": true }
                    }
                }
            }
        }
    })
}

fn metadata_schema() -> Value {
    json!({
        "type": "object",
        "required": ["tool", "version", "command", "timestamp", "schema_version"],
        "properties": {
            "tool": { "const": "telltale" },
            "version": { "type": "string" },
            "command": { "type": "string" },
            "timestamp": { "type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$" },
            "schema_version": { "const": "1" },
            "tool_agent": { "type": "string" },
            "maintainer": { "type": "string" },
            "website": { "type": "string" }
        }
    })
}

/// The complete `session get --json` document: committed as
/// `schema/session-get.v1.json` (TLT-SRS-041).
#[cfg(test)]
pub fn session_get_envelope() -> Value {
    json!({
        "$schema": DRAFT,
        "$id": "https://Telltale.SpacecraftSoftware.org/schema/session-get.v1.json",
        "title": "telltale session get --json",
        "type": "object",
        "required": ["metadata", "data"],
        "additionalProperties": false,
        "properties": {
            "metadata": metadata_schema(),
            "data": session_data()
        }
    })
}

fn fields_parameter() -> Value {
    json!({
        "type": "array",
        "description": "Restrict the data object to these fields",
        "items": {
            "type": "string",
            "enum": ["state", "decided_by", "conflict", "desktop", "wayland_display", "x_display", "sources"]
        }
    })
}

fn format_parameter() -> Value {
    json!({
        "type": "string",
        "description": "Output format",
        "enum": ["json", "jsonl", "yaml", "csv", "explore"],
        "default": "json"
    })
}

/// One schema object per command, in `describe` order.
pub fn commands() -> Vec<Value> {
    vec![
        session_get_command(),
        tray_run_command(),
        bar_watch_command(),
        schema_command(),
        describe_command(),
    ]
}

fn session_get_command() -> Value {
    json!({
        "$schema": DRAFT,
        "command": "telltale session get",
        "description": "Classify the current session as wayland, wayland_xwayland, x11 or unknown.",
        "parameters": {
            "type": "object",
            "properties": { "fields": fields_parameter(), "format": format_parameter() }
        },
        "output_schema": session_data(),
        "exit_codes": { "0": "SUCCESS — classified (unknown included)", "2": "USAGE_ERROR — bad flag or field" },
        "examples": [
            { "command": "telltale session get", "description": "Show the session state as field: value lines" },
            { "command": "telltale session get --json", "description": "Same, as one JSON document" },
            { "command": "telltale session get --json --fields state,conflict", "description": "Only the state and the conflict flag" }
        ],
        "supports_json": true,
        "supports_dry_run": false,
        "idempotent": true,
        "destructive": false
    })
}

fn tray_run_command() -> Value {
    json!({
        "$schema": DRAFT,
        "command": "telltale tray run",
        "description": "Show the session state as a StatusNotifierItem until quit, SIGTERM or SIGINT; SIGHUP re-detects.",
        "parameters": {
            "type": "object",
            "properties": {
                "icon_style": {
                    "type": "string",
                    "enum": ["color", "symbolic", "mono"],
                    "default": "color",
                    "description": "How the icon is coloured"
                },
                "host_timeout": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 86_400,
                    "description": "Exit with code 7 if no tray host appears within this many seconds"
                },
                "theme": { "type": "string", "description": "Steelbore theme slug (Standard §11.6)" }
            }
        },
        "output_schema": { "type": "null", "description": "A daemon: prints nothing on stdout" },
        "exit_codes": {
            "0": "SUCCESS — quit from the menu, SIGTERM, SIGINT, or a native frontend took over the bus name",
            "2": "USAGE_ERROR — bad flag",
            "5": "CONFLICT — another indicator owns org.spacecraftsoftware.Telltale",
            "6": "BUS_UNAVAILABLE — no D-Bus session bus",
            "7": "NO_TRAY_HOST — no StatusNotifierWatcher before --host-timeout"
        },
        "examples": [
            { "command": "telltale tray run", "description": "Run the indicator" },
            { "command": "telltale tray run --host-timeout 30 --json", "description": "Give up after 30 s without a tray host; errors as JSON" }
        ],
        "supports_json": false,
        "supports_dry_run": false,
        "idempotent": false,
        "destructive": false
    })
}

fn bar_watch_command() -> Value {
    json!({
        "$schema": DRAFT,
        "command": "telltale bar watch",
        "description": "Print one status-bar line now and one after each SIGHUP re-detection; no other output.",
        "parameters": {
            "type": "object",
            "required": ["style"],
            "properties": {
                "style": {
                    "type": "string",
                    "enum": ["waybar", "polybar", "plain"],
                    "description": "waybar: one JSON object per line with text, alt, tooltip and class; polybar: text with colour tags; plain: the state slug"
                },
                "theme": { "type": "string", "description": "Steelbore theme slug for polybar colours (Standard §11.6)" }
            }
        },
        "output_schema": {
            "description": "A stream of lines on stdout, not the metadata envelope. The waybar style emits objects of this shape.",
            "type": "object",
            "required": ["text", "alt", "tooltip", "class"],
            "properties": {
                "text": { "type": "string", "enum": ["Wayland", "Wayland+X", "X11", "Unknown"] },
                "alt": { "type": "string", "enum": ["wayland", "wayland_xwayland", "x11", "unknown"] },
                "tooltip": { "type": "string" },
                "class": {
                    "description": "The state slug, or [slug, \"conflict\"] when a corroborator disagrees",
                    "type": ["string", "array"],
                    "items": { "type": "string" }
                }
            }
        },
        "exit_codes": {
            "0": "SUCCESS — SIGTERM, SIGINT, or the reader closed the pipe",
            "1": "GENERAL_FAILURE — stdout failed for another reason",
            "2": "USAGE_ERROR — missing or bad --style"
        },
        "examples": [
            { "command": "telltale bar watch --style waybar", "description": "Feed a Waybar custom module" },
            { "command": "telltale bar watch --style plain --json", "description": "Slug lines; errors as JSON" }
        ],
        "supports_json": false,
        "supports_dry_run": false,
        "idempotent": true,
        "destructive": false
    })
}

fn schema_command() -> Value {
    json!({
        "$schema": DRAFT,
        "command": "telltale schema",
        "description": "Print the JSON Schema of every command, or of one noun or command.",
        "parameters": {
            "type": "object",
            "properties": {
                "noun": { "type": "string", "enum": ["session", "tray", "bar", "schema", "describe"], "description": "Limit to one noun" },
                "verb": { "type": "string", "enum": ["get", "run", "watch"], "description": "Limit to one verb of the noun" },
                "provider": {
                    "type": "string",
                    "enum": ["anthropic", "openai", "gemini", "mcp"],
                    "description": "Wrap the schema for an LLM provider's tool-calling API"
                }
            }
        },
        "output_schema": { "type": "object", "description": "A JSON Schema document; printed without the metadata envelope" },
        "exit_codes": { "0": "SUCCESS", "2": "USAGE_ERROR — bad flag", "3": "NOT_FOUND — no such noun or command" },
        "examples": [
            { "command": "telltale schema", "description": "Every command's schema" },
            { "command": "telltale schema session get --json", "description": "The schema of one command, as JSON" },
            { "command": "telltale schema --provider openai", "description": "Every command as OpenAI tools" }
        ],
        "supports_json": true,
        "supports_dry_run": false,
        "idempotent": true,
        "destructive": false
    })
}

fn describe_command() -> Value {
    json!({
        "$schema": DRAFT,
        "command": "telltale describe",
        "description": "Print the capability manifest and the resolved output profile.",
        "parameters": { "type": "object", "properties": { "format": format_parameter() } },
        "output_schema": {
            "type": "object",
            "required": ["tool", "version", "commands", "profile"],
            "properties": {
                "tool": { "type": "string" },
                "version": { "type": "string" },
                "commands": { "type": "array" },
                "profile": { "type": "object" }
            }
        },
        "exit_codes": { "0": "SUCCESS", "2": "USAGE_ERROR — bad flag" },
        "examples": [
            { "command": "telltale describe", "description": "The manifest as field: value lines" },
            { "command": "telltale describe --json", "description": "The manifest as JSON" }
        ],
        "supports_json": true,
        "supports_dry_run": false,
        "idempotent": true,
        "destructive": false
    })
}

/// The whole-tool schema document.
pub fn full() -> Value {
    json!({
        "$schema": DRAFT,
        "$id": "https://Telltale.SpacecraftSoftware.org/schema/telltale.v1.json",
        "title": "telltale",
        "description": "Shows whether the current session is Wayland, Wayland with XWayland, or X11.",
        "version": env!("CARGO_PKG_VERSION"),
        "commands": commands(),
        "exit_codes": exit_codes(),
        "error_codes": error_codes(),
        "diagnostic_codes": diagnostic_codes(),
        "envelope": {
            "description": "Data commands print {metadata, data} in JSON and YAML; jsonl prints the data object alone on one line; csv prints a header row and one row. `schema` prints the bare schema.",
            "metadata": metadata_schema()
        }
    })
}

/// Selects commands by noun and verb. Returns `None` when nothing matches.
pub fn select(noun: Option<&str>, verb: Option<&str>) -> Option<Vec<Value>> {
    let prefix = match (noun, verb) {
        (None, _) => return Some(commands()),
        (Some(noun), None) => format!("telltale {noun}"),
        (Some(noun), Some(verb)) => format!("telltale {noun} {verb}"),
    };
    let picked: Vec<Value> = commands()
        .into_iter()
        .filter(|c| {
            c["command"]
                .as_str()
                .is_some_and(|name| name == prefix || name.starts_with(&format!("{prefix} ")))
        })
        .collect();
    (!picked.is_empty()).then_some(picked)
}

/// Wraps commands as tool definitions for `provider` (Agentic CLI §5).
pub fn wrap(provider: Provider, commands: &[Value]) -> Value {
    let tool = |c: &Value| {
        let name = c["command"]
            .as_str()
            .unwrap_or("telltale")
            .replace(' ', "_");
        let description = c["description"].clone();
        let parameters = c["parameters"].clone();
        match provider {
            Provider::Anthropic => {
                json!({ "name": name, "description": description, "input_schema": parameters })
            }
            Provider::Openai => json!({
                "type": "function",
                "function": { "name": name, "description": description, "parameters": parameters }
            }),
            Provider::Gemini => {
                json!({ "name": name, "description": description, "parameters": parameters })
            }
            Provider::Mcp => {
                json!({ "name": name, "description": description, "inputSchema": parameters })
            }
        }
    };
    let tools: Vec<Value> = commands.iter().map(tool).collect();
    match provider {
        Provider::Gemini => json!({ "tools": [ { "function_declarations": tools } ] }),
        Provider::Anthropic | Provider::Openai | Provider::Mcp => json!({ "tools": tools }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TLT-SRS-041: the committed contract matches the code. Regenerate with
    // `TELLTALE_BLESS=1 cargo test -p telltale committed_schema`.
    #[test]
    fn committed_schema_matches_code() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../schema/session-get.v1.json"
        );
        let generated = serde_json::to_string_pretty(&session_get_envelope()).unwrap() + "\n";
        if std::env::var_os("TELLTALE_BLESS").is_some() {
            std::fs::write(path, &generated).unwrap();
        }
        let committed = std::fs::read_to_string(path).unwrap();
        assert_eq!(committed, generated, "schema/session-get.v1.json is stale");
    }

    #[test]
    fn schemas_are_valid_draft_2020_12() {
        assert!(jsonschema::draft202012::meta::is_valid(
            &session_get_envelope()
        ));
        assert!(jsonschema::draft202012::meta::is_valid(&full()));
        for command in commands() {
            assert!(jsonschema::draft202012::meta::is_valid(&command));
        }
    }

    #[test]
    fn selection() {
        assert_eq!(select(None, None).map(|v| v.len()), Some(5));
        assert_eq!(select(Some("bar"), Some("watch")).map(|v| v.len()), Some(1));
        assert_eq!(select(Some("tray"), Some("run")).map(|v| v.len()), Some(1));
        assert_eq!(select(Some("session"), None).map(|v| v.len()), Some(1));
        assert_eq!(
            select(Some("session"), Some("get")).map(|v| v.len()),
            Some(1)
        );
        assert!(select(Some("session"), Some("put")).is_none());
        assert!(select(Some("sess"), None).is_none());
    }

    #[test]
    fn every_command_has_two_examples_one_with_json() {
        for command in commands() {
            let examples = command["examples"].as_array().unwrap();
            assert!(examples.len() >= 2, "{}", command["command"]);
            assert!(
                examples
                    .iter()
                    .any(|e| e["command"].as_str().unwrap().contains("--json"))
            );
        }
    }

    #[test]
    fn openai_parameters_all_have_descriptions() {
        for command in commands() {
            for (name, param) in command["parameters"]["properties"].as_object().unwrap() {
                assert!(param.get("description").is_some(), "{name}");
            }
        }
    }

    #[test]
    fn provider_shapes() {
        let cmds = commands();
        assert!(wrap(Provider::Anthropic, &cmds)["tools"][0]["input_schema"].is_object());
        assert!(wrap(Provider::Openai, &cmds)["tools"][0]["function"]["parameters"].is_object());
        assert!(
            wrap(Provider::Gemini, &cmds)["tools"][0]["function_declarations"][0]["parameters"]
                .is_object()
        );
        assert_eq!(
            wrap(Provider::Mcp, &cmds)["tools"][0]["name"],
            "telltale_session_get"
        );
    }
}
