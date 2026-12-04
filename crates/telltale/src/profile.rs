// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output-profile resolution: format (CLI Standard §5), color (§6 of
//! output-modes), severity floor, and accessible mode (Standard §18.1).

use std::collections::HashMap;

use serde::Serialize;

use crate::cli::{ColorArg, FormatArg, GlobalArgs};
use crate::diag::Severity;

/// A snapshot of the process environment, so resolution is testable.
#[derive(Debug, Clone, Default)]
pub struct Env {
    vars: HashMap<String, String>,
}

impl Env {
    /// Captures the environment of this process. Values that are not valid
    /// UTF-8 are converted lossily; none of the variables read here has a
    /// meaningful non-UTF-8 value.
    pub fn from_process() -> Self {
        Self {
            vars: std::env::vars_os()
                .map(|(k, v)| {
                    (
                        k.to_string_lossy().into_owned(),
                        v.to_string_lossy().into_owned(),
                    )
                })
                .collect(),
        }
    }

    #[cfg(test)]
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        Self {
            vars: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// Set to a non-empty value. Presence-based on purpose: harnesses export
    /// descriptive strings such as `AI_AGENT=claude-code_2-1-218_agent`, so
    /// matching `== "1"` would miss them (CLI Standard §5).
    pub fn is_set(&self, name: &str) -> bool {
        self.get(name).is_some_and(|v| !v.is_empty())
    }

    /// Set and not `0` or `false` (the `CI` convention).
    fn is_truthy(&self, name: &str) -> bool {
        self.get(name)
            .is_some_and(|v| !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"))
    }
}

/// The output format actually used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// `field: value` lines for people.
    Human,
    /// One JSON document with `metadata` and `data`.
    Json,
    /// The `data` object as one JSON line.
    Jsonl,
    /// The envelope as YAML.
    Yaml,
    /// RFC 4180 CSV.
    Csv,
}

impl Format {
    pub const fn is_machine(self) -> bool {
        !matches!(self, Self::Human)
    }
}

/// Why the format was chosen (first matching rule of the cascade).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    /// `--json` or `--format`.
    Explicit,
    /// `AI_AGENT` or `AGENT` is set.
    Agent,
    /// `CI` is truthy.
    Ci,
    /// stdout is a terminal.
    Human,
    /// stdout is a pipe or file.
    Pipe,
}

/// The resolved output profile, shared by every command.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent switches reported as is by `describe`"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub kind: ProfileKind,
    pub format: Format,
    pub color: bool,
    pub interactive: bool,
    /// Pretty-print JSON (explicit `--json` on a terminal only).
    #[serde(skip)]
    pub pretty: bool,
    pub severity_floor: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_agent: Option<&'static str>,
    pub accessible: bool,
    pub accessible_source: &'static str,
    /// Set when `--format explore` was asked for; Telltale has no explorer.
    #[serde(skip)]
    pub explore_requested: bool,
    #[serde(skip)]
    pub print0: bool,
}

/// Resolves the profile from the parsed flags, the environment and whether
/// stdout is a terminal.
pub fn resolve(args: &GlobalArgs, env: &Env, stdout_tty: bool) -> Profile {
    let agent = env.is_set("AI_AGENT") || env.is_set("AGENT");
    let ci = env.is_truthy("CI");
    let explicit = if args.json {
        Some(FormatArg::Json)
    } else {
        args.format
    };

    let (kind, format) = match explicit {
        Some(arg) => (ProfileKind::Explicit, from_arg(arg)),
        None if agent => (ProfileKind::Agent, Format::Json),
        None if ci => (ProfileKind::Ci, Format::Json),
        None if stdout_tty => (ProfileKind::Human, Format::Human),
        None => (ProfileKind::Pipe, Format::Json),
    };

    let color = !format.is_machine() && color_enabled(args, env, stdout_tty);
    let severity_floor = if args.quiet {
        Severity::Error
    } else if args.verbose {
        Severity::Info
    } else if agent {
        Severity::Warn
    } else {
        Severity::Ok
    };
    let (accessible, accessible_source) = accessible_mode(args, env);

    Profile {
        kind,
        format,
        color,
        interactive: false,
        pretty: explicit.is_some() && stdout_tty && format == Format::Json,
        severity_floor,
        tool_agent: tool_agent(env),
        accessible,
        accessible_source,
        explore_requested: explicit == Some(FormatArg::Explore),
        print0: args.print0,
    }
}

/// Best-effort profile for errors raised before the flags parse: honors a
/// literal `--json` or `--format` in the raw arguments, then the cascade.
pub fn resolve_early(raw_args: &[String], env: &Env, stdout_tty: bool) -> Profile {
    let mut args = GlobalArgs {
        json: false,
        format: None,
        fields: None,
        dry_run: false,
        verbose: false,
        quiet: false,
        no_color: false,
        color: None,
        version: false,
        absolute_time: false,
        print0: false,
        yes: false,
        force: false,
        accessible: false,
        no_accessible: false,
        theme: None,
    };
    let mut iter = raw_args.iter().peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--json" => args.json = true,
            "--format" => args.format = iter.peek().and_then(|v| parse_format(v)),
            other => {
                if let Some(value) = other.strip_prefix("--format=") {
                    args.format = parse_format(value);
                }
            }
        }
    }
    resolve(&args, env, stdout_tty)
}

fn parse_format(value: &str) -> Option<FormatArg> {
    <FormatArg as clap::ValueEnum>::from_str(value, false).ok()
}

const fn from_arg(arg: FormatArg) -> Format {
    match arg {
        // Telltale has no interactive explorer; `main` warns about the fallback.
        FormatArg::Json | FormatArg::Explore => Format::Json,
        FormatArg::Jsonl => Format::Jsonl,
        FormatArg::Yaml => Format::Yaml,
        FormatArg::Csv => Format::Csv,
    }
}

/// Color precedence (CLI Standard output-modes §6). Machine formats never
/// color; the caller has already excluded them.
fn color_enabled(args: &GlobalArgs, env: &Env, stdout_tty: bool) -> bool {
    if args.no_color || args.color == Some(ColorArg::Never) {
        return false;
    }
    if args.color == Some(ColorArg::Always) {
        return true;
    }
    if env.is_set("FORCE_COLOR") {
        return true;
    }
    if env.is_set("NO_COLOR") || env.get("CLICOLOR") == Some("0") || env.get("TERM") == Some("dumb")
    {
        return false;
    }
    stdout_tty
}

/// Accessible-mode precedence (Standard §18.1): flag, `SPACECRAFT_A11Y`,
/// configuration (none yet), then unambiguous hints. `NO_COLOR` is treated
/// as a color preference, not as an accessibility request: it already
/// selects the `steelbore-mono` variant (§11.6).
fn accessible_mode(args: &GlobalArgs, env: &Env) -> (bool, &'static str) {
    if args.accessible {
        return (true, "--accessible");
    }
    if args.no_accessible {
        return (false, "--no-accessible");
    }
    match env.get("SPACECRAFT_A11Y") {
        Some("1") => return (true, "SPACECRAFT_A11Y"),
        Some("0") => return (false, "SPACECRAFT_A11Y"),
        _ => {}
    }
    if env.get("TERM") == Some("dumb") {
        return (true, "TERM=dumb");
    }
    if env.get("GTK_MODULES").is_some_and(|m| {
        m.split(':')
            .any(|x| x == "gail" || x == "atk-bridge" || x == "gail:atk")
    }) {
        return (true, "GTK_MODULES");
    }
    (false, "default")
}

/// The informational agent label (never a behavioral switch).
fn tool_agent(env: &Env) -> Option<&'static str> {
    [
        ("CLAUDECODE", "claude-code"),
        ("CURSOR_AGENT", "cursor"),
        ("GEMINI_CLI", "gemini-cli"),
        ("CODEX_SANDBOX", "codex"),
    ]
    .into_iter()
    .find(|(var, _)| env.is_set(var))
    .map(|(_, label)| label)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::Cli;

    fn profile(argv: &[&str], env: &[(&str, &str)], tty: bool) -> Profile {
        let mut full = vec!["telltale"];
        full.extend_from_slice(argv);
        let cli = Cli::try_parse_from(full).unwrap();
        resolve(&cli.global, &Env::from_pairs(env), tty)
    }

    // TLT-SRS-043: presence-based, with a descriptive value.
    #[test]
    fn descriptive_ai_agent_value_selects_agent_mode() {
        let p = profile(
            &["describe"],
            &[("AI_AGENT", "claude-code_2-1-218_agent")],
            true,
        );
        assert_eq!(p.kind, ProfileKind::Agent);
        assert_eq!(p.format, Format::Json);
        assert!(!p.color);
        assert_eq!(p.severity_floor, Severity::Warn);
    }

    #[test]
    fn agent_alias_and_ci() {
        assert_eq!(
            profile(&["describe"], &[("AGENT", "x")], true).kind,
            ProfileKind::Agent
        );
        assert_eq!(
            profile(&["describe"], &[("CI", "true")], true).kind,
            ProfileKind::Ci
        );
        assert_eq!(
            profile(&["describe"], &[("CI", "false")], true).kind,
            ProfileKind::Human
        );
        assert_eq!(
            profile(&["describe"], &[("AI_AGENT", "")], true).kind,
            ProfileKind::Human
        );
    }

    #[test]
    fn explicit_flag_beats_environment() {
        let p = profile(
            &["describe", "--format", "yaml"],
            &[("AI_AGENT", "x")],
            false,
        );
        assert_eq!((p.kind, p.format), (ProfileKind::Explicit, Format::Yaml));
    }

    #[test]
    fn pipe_selects_compact_json() {
        let p = profile(&["describe"], &[], false);
        assert_eq!(
            (p.kind, p.format, p.pretty),
            (ProfileKind::Pipe, Format::Json, false)
        );
        assert!(profile(&["describe", "--json"], &[], true).pretty);
    }

    #[test]
    fn color_precedence() {
        assert!(profile(&["describe"], &[], true).color);
        assert!(!profile(&["describe"], &[("NO_COLOR", "1")], true).color);
        assert!(
            profile(
                &["describe"],
                &[("NO_COLOR", "1"), ("FORCE_COLOR", "1")],
                true
            )
            .color
        );
        assert!(!profile(&["describe", "--no-color"], &[("FORCE_COLOR", "1")], true).color);
        assert!(!profile(&["describe", "--json", "--color", "always"], &[], true).color);
    }

    #[test]
    fn severity_floor_flags_beat_agent() {
        assert_eq!(
            profile(&["describe", "-q"], &[], true).severity_floor,
            Severity::Error
        );
        assert_eq!(
            profile(&["describe", "-v"], &[("AI_AGENT", "x")], true).severity_floor,
            Severity::Info
        );
    }

    #[test]
    fn accessible_precedence() {
        let p = profile(
            &["describe", "--no-accessible"],
            &[("SPACECRAFT_A11Y", "1")],
            true,
        );
        assert_eq!(
            (p.accessible, p.accessible_source),
            (false, "--no-accessible")
        );
        let p = profile(&["describe"], &[("SPACECRAFT_A11Y", "1")], true);
        assert_eq!(
            (p.accessible, p.accessible_source),
            (true, "SPACECRAFT_A11Y")
        );
        let p = profile(
            &["describe"],
            &[("SPACECRAFT_A11Y", "0"), ("TERM", "dumb")],
            true,
        );
        assert!(!p.accessible);
        assert!(profile(&["describe"], &[("TERM", "dumb")], true).accessible);
        assert!(!profile(&["describe"], &[("NO_COLOR", "1")], true).accessible);
    }

    #[test]
    fn early_profile_reads_raw_format_flags() {
        let env = Env::default();
        let raw = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            resolve_early(&raw(&["--json", "bogus"]), &env, true).format,
            Format::Json
        );
        assert_eq!(
            resolve_early(&raw(&["--format=csv"]), &env, true).format,
            Format::Csv
        );
        assert_eq!(
            resolve_early(&raw(&["bogus"]), &env, true).format,
            Format::Human
        );
    }
}
