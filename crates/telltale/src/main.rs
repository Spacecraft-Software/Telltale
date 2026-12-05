// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale`: shows whether the current session is Wayland, Wayland with
//! XWayland, or X11.
//!
//! Follows the Spacecraft Software CLI Standard v1.1.0: noun-verb commands,
//! the shared global flags, the output-mode cascade, the `metadata` + `data`
//! envelope, and structured errors on stderr.

mod bar;
mod cli;
mod commands;
mod diag;
mod profile;
mod render;
mod schema;
mod theme;
mod tray;

use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

use clap::Parser;
use clap::error::ErrorKind;

use crate::cli::{BarVerb, Cli, Command, SessionVerb, TrayVerb};
use crate::diag::{AppError, Diagnostic, Severity, exit};
use crate::profile::{Env, Profile};

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let text_args: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let command = invocation(&text_args);
    install_panic_hook(command.clone());

    let env = Env::from_process();
    let stdout_tty = std::io::stdout().is_terminal();
    match run(&args, &text_args, &env, stdout_tty, &command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            let (error, profile) = *failure;
            error.emit(&profile);
            ExitCode::from(error.exit_code())
        }
    }
}

fn run(
    args: &[OsString],
    text_args: &[String],
    env: &Env,
    stdout_tty: bool,
    command: &str,
) -> Result<(), Box<(AppError, Profile)>> {
    let early = || profile::resolve_early(text_args, env, stdout_tty);

    // TLT-SRS-054: hostile or hallucinated control characters never reach
    // the parser.
    if let Some(bad) = args.iter().find(|a| has_control_byte(a.as_bytes())) {
        let error = AppError::new(
            "INVALID_ARGUMENT",
            exit::USAGE_ERROR,
            format!(
                "argument {:?} contains a control character",
                bad.to_string_lossy()
            ),
            "telltale --help",
            command,
        );
        return Err(Box::new((error, early())));
    }

    let cli = match Cli::try_parse_from(
        std::iter::once(OsString::from("telltale")).chain(args.iter().cloned()),
    ) {
        Ok(cli) => cli,
        Err(e) if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            // Help goes to stdout and is the successful answer.
            let _ = e.print();
            return Ok(());
        }
        Err(e) => {
            let code = if e.kind() == ErrorKind::MissingRequiredArgument
                || e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            {
                "MISSING_ARGUMENT"
            } else {
                "INVALID_ARGUMENT"
            };
            let error = AppError::new(
                code,
                exit::USAGE_ERROR,
                clap_message(&e),
                help_hint(text_args),
                command,
            );
            return Err(Box::new((error, early())));
        }
    };

    let profile = profile::resolve(&cli.global, env, stdout_tty);
    announce(&profile, command);
    let (config, config_warning) = theme::load_config(env);
    if let Some(reason) = config_warning {
        Diagnostic::new(
            Severity::Warn,
            "CONFIG_UNREADABLE",
            "configuration file ignored",
            command,
        )
        .reason(reason)
        .emit(&profile);
    }
    let renders_graphics = matches!(
        cli.command,
        Some(Command::Tray { .. } | Command::Bar { .. })
    );
    if !renders_graphics {
        // The tray and bar resolve their own theme, with the desktop portal consulted.
        let resolved =
            theme::resolve_theme(&profile, cli.global.theme.as_deref(), &config, env, None);
        tray::report_theme(&profile, &resolved, command);
    }

    let output = dispatch(&cli, &profile, env, &config, command);
    let text = output.map_err(|e| Box::new((e, profile.clone())))?;
    write_stdout(&text).map_err(|e| Box::new((e, profile)))
}

/// Runs the selected command and returns its stdout text.
fn dispatch(
    cli: &Cli,
    profile: &Profile,
    env: &Env,
    config: &theme::Config,
    command: &str,
) -> Result<String, AppError> {
    let fields = cli.global.fields.as_deref();
    if cli.global.version {
        commands::version(profile, command)
    } else {
        match &cli.command {
            Some(Command::Session {
                verb: SessionVerb::Get,
            }) => commands::session_get(profile, fields, command),
            Some(Command::Describe) => commands::describe(profile, fields, command),
            Some(Command::Tray {
                verb:
                    TrayVerb::Run {
                        icon_style,
                        host_timeout,
                    },
            }) => {
                let options = tray::Options {
                    icon_style: *icon_style,
                    host_timeout: *host_timeout,
                    theme_flag: cli.global.theme.clone(),
                };
                tray::run(profile, env, config, &options, command).map(|()| String::new())
            }
            Some(Command::Bar {
                verb: BarVerb::Watch { style },
            }) => {
                let resolved = theme::resolve_theme(
                    profile,
                    cli.global.theme.as_deref(),
                    config,
                    env,
                    Some(theme::read_portal()),
                );
                tray::report_theme(profile, &resolved, command);
                bar::watch(*style, &resolved, command).map(|()| String::new())
            }
            Some(Command::Schema {
                noun,
                verb,
                provider,
            }) => commands::schema(
                profile,
                noun.as_deref(),
                verb.as_deref(),
                *provider,
                command,
            ),
            None => Err(AppError::new(
                "MISSING_ARGUMENT",
                exit::USAGE_ERROR,
                "no command given",
                "telltale session get",
                command,
            )),
        }
    }
}

/// Emits the warnings and `--verbose` narration that follow resolution.
fn announce(profile: &Profile, command: &str) {
    if profile.explore_requested {
        Diagnostic::new(
            Severity::Warn,
            "TUI_FALLBACK",
            "interactive explore mode unavailable; falling back to `--format json`",
            command,
        )
        .reason("telltale has no interactive explorer")
        .hint(
            command
                .replace("--format explore", "--json")
                .replace("--format=explore", "--json"),
        )
        .emit(profile);
    }
    Diagnostic::new(
        Severity::Info,
        "OUTPUT_PROFILE",
        format!(
            "output format {:?} chosen by rule {:?}; color {}",
            profile.format,
            profile.kind,
            if profile.color { "on" } else { "off" }
        ),
        command,
    )
    .emit(profile);
    Diagnostic::new(
        Severity::Info,
        "ACCESSIBLE_MODE",
        format!(
            "accessible mode {} (decided by {})",
            if profile.accessible { "on" } else { "off" },
            profile.accessible_source
        ),
        command,
    )
    .emit(profile);
}

/// Bytes rejected in arguments: C0 controls except tab, LF and CR.
fn has_control_byte(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .any(|&b| matches!(b, 0x00..=0x08 | 0x0B..=0x0C | 0x0E..=0x1F))
}

fn invocation(args: &[String]) -> String {
    std::iter::once("telltale")
        .chain(args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The first line of a clap error, without its `error: ` prefix.
fn clap_message(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let mut lines = rendered.lines().map(str::trim).filter(|l| {
        !l.is_empty() && !l.starts_with("Usage:") && !l.starts_with("For more information")
    });
    let Some(first) = lines.next() else {
        return "invalid arguments".to_owned();
    };
    let first = first.trim_start_matches("error: ");
    // "the following required arguments were not provided:" lists them on
    // the next lines; keep the message one line by joining them.
    if first.ends_with(':') {
        let rest: Vec<&str> = lines
            .take_while(|l| l.starts_with("--") || l.starts_with('<'))
            .collect();
        if !rest.is_empty() {
            return format!("{first} {}", rest.join(", "));
        }
    }
    first.to_owned()
}

/// A runnable `--help` hint for the command the user was typing.
fn help_hint(args: &[String]) -> String {
    let has = |word: &str| args.iter().any(|a| a == word);
    if has("session") {
        "telltale session get --help".to_owned()
    } else if has("schema") {
        "telltale schema --help".to_owned()
    } else if has("bar") {
        "telltale bar watch --help".to_owned()
    } else if has("tray") {
        "telltale tray run --help".to_owned()
    } else if has("describe") {
        "telltale describe --help".to_owned()
    } else {
        "telltale --help".to_owned()
    }
}

fn write_stdout(text: &str) -> Result<(), AppError> {
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        // The reader went away (`telltale session get | head -1`); that is fine.
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("could not write output: {e}"),
            "telltale describe --json",
            "telltale",
        )),
        Ok(()) => Ok(()),
    }
}

/// A panic is a bug. Report it as a structured `INTERNAL_ERROR` before the
/// process aborts (CLI Standard exit-codes §5); with `panic = "abort"` the
/// exit status is 134.
fn install_panic_hook(command: String) {
    std::panic::set_hook(Box::new(move |info| {
        let exit_code: u8 = if cfg!(panic = "abort") { 134 } else { 101 };
        let error = AppError::new(
            "INTERNAL_ERROR",
            exit_code,
            format!("internal error: {info}").replace('\n', " "),
            "telltale describe --json",
            &command,
        );
        let line =
            serde_json::to_string(&serde_json::json!({ "error": error })).unwrap_or_default();
        let mut stderr = std::io::stderr().lock();
        let _ = writeln!(stderr, "{line}");
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_bytes() {
        assert!(has_control_byte(b"a\x1bb"));
        assert!(has_control_byte(b"\x00"));
        assert!(has_control_byte(b"\x0b"));
        assert!(!has_control_byte(b"tab\tok"));
        assert!(!has_control_byte(b"line\nok\r"));
        assert!(!has_control_byte("wayland·ok".as_bytes()));
    }

    #[test]
    fn hints_are_runnable_help_commands() {
        let args = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            help_hint(&args(&["session", "bogus"])),
            "telltale session get --help"
        );
        assert_eq!(help_hint(&args(&["--frob"])), "telltale --help");
    }
}

// Rust guideline compliant 2026-05-18
