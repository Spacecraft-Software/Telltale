// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end tests of the `telltale` binary against the CLI Standard.
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed unwrap is a failed test"
)]

use assert_cmd::Command;
use serde_json::Value;

/// A command with an empty environment, so the host session never leaks in.
fn telltale() -> Command {
    let mut cmd = Command::cargo_bin("telltale").unwrap();
    cmd.env_clear();
    cmd
}

fn json_stdout(args: &[&str]) -> Value {
    let output = telltale().args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Runs a failing command and returns (exit code, parsed stderr error).
fn json_error(args: &[&str]) -> (i32, Value) {
    let output = telltale().args(args).output().unwrap();
    let code = output.status.code().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let line = stderr
        .lines()
        .find(|l| l.starts_with("{\"error\""))
        .unwrap_or_else(|| panic!("no error object: {stderr}"));
    assert!(
        output.stdout.is_empty(),
        "stdout must stay empty on failure"
    );
    (code, serde_json::from_str(line).unwrap())
}

fn is_utc_timestamp(value: &Value) -> bool {
    let s = value.as_str().unwrap_or_default();
    s.len() == 20 && s.ends_with('Z') && s.as_bytes()[10] == b'T' && jiff_like(s)
}

fn jiff_like(s: &str) -> bool {
    s.chars().enumerate().all(|(i, c)| match i {
        4 | 7 => c == '-',
        10 => c == 'T',
        13 | 16 => c == ':',
        19 => c == 'Z',
        _ => c.is_ascii_digit(),
    })
}

// TLT-SRS-040, TLT-SRS-041, TLT-SRS-056
#[test]
fn session_get_json_matches_the_committed_schema() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/session-get.v1.json")).unwrap();
    let doc = json_stdout(&["session", "get", "--json"]);
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator.iter_errors(&doc).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}\n{doc}");
    assert!(is_utc_timestamp(&doc["metadata"]["timestamp"]));
    // Empty environment: nothing is reachable, and that is a valid answer.
    assert_eq!(doc["data"]["state"], "unknown");
}

// TLT-SRS-055: piped output is compact JSON without null fields.
#[test]
fn piped_output_is_compact_json_without_nulls() {
    let output = telltale().args(["session", "get"]).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(!text.contains(":null"));
    serde_json::from_str::<Value>(&text).unwrap();
}

// TLT-SRS-043: presence-based agent detection with a descriptive value.
#[test]
fn descriptive_ai_agent_value_is_detected() {
    let output = telltale()
        .env("AI_AGENT", "claude-code_2-1-218_agent")
        .args(["describe"])
        .output()
        .unwrap();
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    let profile = &doc["data"]["profile"];
    assert_eq!(profile["kind"], "agent");
    assert_eq!(profile["format"], "json");
    assert_eq!(profile["color"], false);
    assert_eq!(profile["interactive"], false);
}

// TLT-SRS-044: every global flag is accepted.
#[test]
fn every_global_flag_is_accepted() {
    for flags in [
        vec!["--json"],
        vec!["--format", "json"],
        vec!["--format", "jsonl"],
        vec!["--format", "yaml"],
        vec!["--format", "csv"],
        vec!["--fields", "state"],
        vec!["--dry-run"],
        vec!["--verbose"],
        vec!["-v"],
        vec!["--quiet"],
        vec!["-q"],
        vec!["--no-color"],
        vec!["--color", "always"],
        vec!["--absolute-time"],
        vec!["--print0"],
        vec!["-0"],
        vec!["--yes"],
        vec!["--force"],
        vec!["--accessible"],
        vec!["--no-accessible"],
    ] {
        let mut args = vec!["session", "get"];
        args.extend(&flags);
        telltale().args(&args).assert().success();
    }
}

#[test]
fn verbose_and_quiet_together_are_a_usage_error() {
    let (code, error) = json_error(&["session", "get", "-v", "-q"]);
    assert_eq!(code, 2);
    assert_eq!(error["error"]["exit_code"], 2);
}

// TLT-SRS-045, TLT-SRS-046, TLT-SRS-047
#[test]
fn usage_error_is_structured_with_a_runnable_hint() {
    let (code, error) = json_error(&["session", "get", "--frobnicate"]);
    assert_eq!(code, 2);
    let e = &error["error"];
    assert_eq!(e["code"], "INVALID_ARGUMENT");
    assert_eq!(e["exit_code"], 2);
    for field in ["message", "hint", "timestamp", "command", "docs_url"] {
        assert!(e[field].as_str().is_some_and(|v| !v.is_empty()), "{field}");
    }
    assert!(is_utc_timestamp(&e["timestamp"]));
    let hint = e["hint"].as_str().unwrap();
    assert!(hint.starts_with("telltale "));
    // The hint really runs.
    let parts: Vec<&str> = hint.split_whitespace().skip(1).collect();
    telltale().args(&parts).assert().success();
}

#[test]
fn missing_command_is_a_usage_error() {
    let (code, error) = json_error(&[]);
    assert_eq!(
        (code, error["error"]["code"].as_str()),
        (2, Some("MISSING_ARGUMENT"))
    );
}

// TLT-SRS-054
#[test]
fn control_characters_are_rejected() {
    let (code, error) = json_error(&["session", "get", "--fields", "state\u{1b}[31m"]);
    assert_eq!(code, 2);
    assert_eq!(error["error"]["code"], "INVALID_ARGUMENT");
}

// TLT-SRS-057
#[test]
fn fields_restrict_the_data_object() {
    let doc = json_stdout(&["session", "get", "--json", "--fields", "state,conflict"]);
    let keys: Vec<&String> = doc["data"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["state", "conflict"]);
    let (code, error) = json_error(&["session", "get", "--json", "--fields", "colour"]);
    assert_eq!(code, 2);
    assert_eq!(error["error"]["hint"], "telltale schema session get");
}

// TLT-SRS-048
#[test]
fn schema_is_draft_2020_12_and_documents_exit_codes() {
    let doc = json_stdout(&["schema"]);
    assert!(jsonschema::draft202012::meta::is_valid(&doc));
    assert_eq!(doc["commands"].as_array().unwrap().len(), 5);
    for code in ["0", "1", "2", "3", "5", "6", "7"] {
        assert!(doc["exit_codes"].get(code).is_some(), "exit code {code}");
    }
    let one = json_stdout(&["schema", "session", "get"]);
    assert_eq!(one["command"], "telltale session get");
    let (code, error) = json_error(&["schema", "session", "put"]);
    assert_eq!(
        (code, error["error"]["code"].as_str()),
        (3, Some("NOT_FOUND"))
    );
}

// TLT-SRS-049
#[test]
fn schema_provider_wrappings() {
    let openai = json_stdout(&["schema", "--provider", "openai"]);
    assert_eq!(openai["tools"][0]["type"], "function");
    let gemini = json_stdout(&["schema", "session", "get", "--provider", "gemini"]);
    assert_eq!(
        gemini["tools"][0]["function_declarations"][0]["name"],
        "telltale_session_get"
    );
}

// TLT-SRS-050
#[test]
fn describe_reports_the_profile() {
    let doc = json_stdout(&["describe", "--json"]);
    let profile = &doc["data"]["profile"];
    assert_eq!(profile["kind"], "explicit");
    assert_eq!(profile["format"], "json");
    assert!(profile.get("color").is_some());
    assert!(profile.get("interactive").is_some());
    assert_eq!(doc["data"]["mcp_available"], false);
}

// TLT-SRS-051
#[test]
fn version_names_the_maintainer_and_project() {
    let doc = json_stdout(&["--version", "--json"]);
    assert_eq!(
        doc["metadata"]["maintainer"],
        "Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>"
    );
    assert_eq!(
        doc["metadata"]["website"],
        "https://Telltale.SpacecraftSoftware.org/"
    );
    // Human form, forced through a non-machine profile is not possible when
    // piped; check the JSON data carries the same line.
    assert_eq!(doc["data"]["maintainer"], doc["metadata"]["maintainer"]);
}

// TLT-SRS-052
#[test]
fn help_has_examples_and_footer() {
    for args in [
        vec!["--help"],
        vec!["session", "get", "--help"],
        vec!["schema", "--help"],
        vec!["describe", "--help"],
    ] {
        let output = telltale().args(&args).output().unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        let examples = text
            .lines()
            .filter(|l| l.trim_start().starts_with("telltale ") || l.contains(" telltale "))
            .count();
        assert!(examples >= 2, "{args:?}:\n{text}");
        assert!(text.contains("--json"), "{args:?}");
        assert!(
            text.contains("https://Telltale.SpacecraftSoftware.org/"),
            "{args:?}"
        );
        assert!(text.contains("Mohamed Hammad"), "{args:?}");
    }
}

#[test]
fn verbose_reports_accessible_mode_on_stderr() {
    let output = telltale()
        .env("SPACECRAFT_A11Y", "1")
        .args(["session", "get", "--json", "--verbose"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let line = stderr
        .lines()
        .find(|l| l.contains("ACCESSIBLE_MODE"))
        .unwrap();
    let diag: Value = serde_json::from_str(line).unwrap();
    assert_eq!(diag["diagnostic"]["severity"], "info");
    assert!(
        diag["diagnostic"]["message"]
            .as_str()
            .unwrap()
            .contains("SPACECRAFT_A11Y")
    );
    // Diagnostics never reach stdout.
    serde_json::from_slice::<Value>(&output.stdout).unwrap();
}

#[test]
fn explore_falls_back_to_json_with_a_warning() {
    let output = telltale()
        .args(["session", "get", "--format", "explore"])
        .output()
        .unwrap();
    assert!(output.status.success());
    serde_json::from_slice::<Value>(&output.stdout).unwrap();
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("TUI_FALLBACK")
    );
}

#[test]
fn other_formats_render() {
    let jsonl = telltale()
        .args(["session", "get", "--format", "jsonl"])
        .output()
        .unwrap();
    let record: Value = serde_json::from_slice(&jsonl.stdout).unwrap();
    assert_eq!(record["state"], "unknown");
    let csv = telltale()
        .args(["session", "get", "--format", "csv"])
        .output()
        .unwrap();
    let csv = String::from_utf8(csv.stdout).unwrap();
    assert!(
        csv.starts_with("state,decided_by,conflict,desktop,sources\r\n"),
        "{csv}"
    );
    let yaml = telltale()
        .args(["session", "get", "--format", "yaml"])
        .output()
        .unwrap();
    assert!(
        String::from_utf8(yaml.stdout)
            .unwrap()
            .contains("state: unknown")
    );
}

#[test]
fn output_is_utf8_without_bom() {
    let output = telltale().args(["describe"]).output().unwrap();
    assert!(!output.stdout.starts_with(&[0xEF, 0xBB, 0xBF]));
    String::from_utf8(output.stdout).unwrap();
}

// TLT-SRS-053, TLT-SRS-081: --verbose names the theme; accessible mode picks
// the high-contrast sibling of the base palette.
#[test]
fn verbose_reports_the_theme_and_accessible_mode_lifts_it() {
    let theme_line = |args: &[&str], env: &[(&str, &str)]| -> String {
        let output = telltale()
            .envs(env.iter().copied())
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let line = stderr
            .lines()
            .find(|l| l.contains("\"THEME\""))
            .unwrap_or_else(|| panic!("no THEME line: {stderr}"));
        let diag: Value = serde_json::from_str(line).unwrap();
        diag["diagnostic"]["message"].as_str().unwrap().to_owned()
    };
    let plain = theme_line(&["session", "get", "--json", "--verbose"], &[]);
    assert!(plain.starts_with("theme steelbore "), "{plain}");
    let lifted = theme_line(
        &["session", "get", "--json", "--verbose", "--accessible"],
        &[],
    );
    assert!(
        lifted.starts_with("theme steelbore-high-contrast "),
        "{lifted}"
    );
    let chosen = theme_line(
        &["session", "get", "--json", "--verbose"],
        &[("SPACECRAFT_THEME", "tokyonight")],
    );
    assert!(
        chosen.contains("base tokyonight from SPACECRAFT_THEME"),
        "{chosen}"
    );
    let mono = theme_line(
        &["session", "get", "--json", "--verbose"],
        &[("NO_COLOR", "1")],
    );
    assert!(mono.starts_with("theme steelbore-mono "), "{mono}");
}
