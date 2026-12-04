// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command handlers. Each returns the text to print on stdout.

use serde_json::{Value, json};
use telltale_core::{SystemProbes, detect};

use crate::cli::Provider;
use crate::diag::{AppError, exit};
use crate::profile::{Format, Profile};
use crate::render::{Metadata, render, select_fields};
use crate::schema;

const WEBSITE: &str = "https://Telltale.SpacecraftSoftware.org/";
const MAINTAINER: &str = "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

/// `telltale session get` (TLT-SRS-040).
pub fn session_get(
    profile: &Profile,
    fields: Option<&[String]>,
    command: &str,
) -> Result<String, AppError> {
    let detection = detect(&SystemProbes::new());
    let data = serde_json::to_value(&detection).map_err(|e| internal(&e, command))?;
    let data = select_fields(data, fields, command, "telltale schema session get")?;
    render(&data, Metadata::new(command, profile), profile)
}

/// `telltale describe` (TLT-SRS-050).
pub fn describe(
    profile: &Profile,
    fields: Option<&[String]>,
    command: &str,
) -> Result<String, AppError> {
    let commands: Vec<Value> = schema::commands()
        .iter()
        .map(|c| {
            json!({
                "name": c["command"],
                "description": c["description"],
                "supports_json": c["supports_json"],
                "supports_dry_run": c["supports_dry_run"],
                "idempotent": c["idempotent"],
                "destructive": c["destructive"]
            })
        })
        .collect();
    let data = json!({
        "tool": "telltale",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Shows whether the current session is Wayland, Wayland with XWayland, or X11",
        "license": "GPL-3.0-or-later",
        "homepage": WEBSITE,
        "commands": commands,
        "global_flags": [
            "--json", "--format", "--fields", "--dry-run", "--verbose", "--quiet",
            "--no-color", "--color", "--help", "--version", "--absolute-time",
            "--print0", "--yes", "--force", "--accessible", "--no-accessible"
        ],
        "output_formats": ["json", "jsonl", "yaml", "csv", "explore"],
        "mcp_available": false,
        "schema_command": "telltale schema",
        "context_files": ["AGENTS.md", "CLAUDE.md", "SKILL.md", "CONTRIBUTING.md"],
        "profile": profile
    });
    let data = select_fields(data, fields, command, "telltale schema describe")?;
    render(&data, Metadata::new(command, profile), profile)
}

/// `telltale schema [noun [verb]] [--provider P]` (TLT-SRS-048, TLT-SRS-049).
///
/// Prints the bare schema document, without the metadata envelope, so it
/// can be pasted into a tool-calling API as is.
pub fn schema(
    profile: &Profile,
    noun: Option<&str>,
    verb: Option<&str>,
    provider: Option<Provider>,
    command: &str,
) -> Result<String, AppError> {
    let document = if noun.is_none() && provider.is_none() {
        schema::full()
    } else {
        {
            let picked = schema::select(noun, verb).ok_or_else(|| {
                let target = [noun, verb]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ");
                AppError::new(
                    "NOT_FOUND",
                    exit::NOT_FOUND,
                    format!("no command `telltale {target}`"),
                    "telltale describe --json",
                    command,
                )
            })?;
            match (provider, picked.as_slice()) {
                (Some(provider), _) => schema::wrap(provider, &picked),
                (None, [one]) => one.clone(),
                (None, _) => json!({ "commands": picked }),
            }
        }
    };
    let text = if profile.pretty || profile.format == Format::Human {
        serde_json::to_string_pretty(&document)
    } else {
        serde_json::to_string(&document)
    }
    .map_err(|e| internal(&e, command))?;
    Ok(text + "\n")
}

/// `telltale --version` (TLT-SRS-051).
pub fn version(profile: &Profile, command: &str) -> Result<String, AppError> {
    if profile.format == Format::Human {
        return Ok(format!(
            "telltale {}\nMaintained by {MAINTAINER}\n{WEBSITE}\nLicense: GPL-3.0-or-later\n",
            env!("CARGO_PKG_VERSION")
        ));
    }
    let data = json!({
        "tool": "telltale",
        "version": env!("CARGO_PKG_VERSION"),
        "maintainer": MAINTAINER,
        "website": WEBSITE,
        "license": "GPL-3.0-or-later"
    });
    let mut metadata = Metadata::new(command, profile);
    metadata.maintainer = Some(MAINTAINER);
    metadata.website = Some(WEBSITE);
    render(&data, metadata, profile)
}

fn internal(error: &dyn std::fmt::Display, command: &str) -> AppError {
    AppError::new(
        "INTERNAL_ERROR",
        exit::GENERAL_FAILURE,
        format!("could not serialize output: {error}"),
        "telltale describe --json",
        command,
    )
}
