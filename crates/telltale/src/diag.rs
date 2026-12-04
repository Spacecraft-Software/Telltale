// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Errors and diagnostics on stderr (CLI Standard §1 rule 8, diagnostics.md).

use std::fmt::{self, Display, Formatter, Write as _};
use std::io::Write;

use serde::Serialize;

use crate::profile::Profile;

/// Exit codes (CLI Standard §4 plus Telltale's documented codes 6 and 7).
pub mod exit {
    pub const GENERAL_FAILURE: u8 = 1;
    pub const USAGE_ERROR: u8 = 2;
    pub const NOT_FOUND: u8 = 3;
}

/// Diagnostic severity, ordered from most to least severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warn,
    Ok,
    Info,
}

impl Severity {
    const fn tag(self) -> &'static str {
        match self {
            Self::Error => "[ERROR]",
            Self::Warn => "[WARN]",
            Self::Ok => "[OK]",
            Self::Info => "[INFO]",
        }
    }
}

/// Returns the current UTC time as `YYYY-MM-DDTHH:MM:SSZ` (TLT-SRS-056).
pub fn timestamp() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// A failed command: rendered as the structured `error` object in machine
/// mode, or as an `[ERROR]` line with a `hint:` line for people.
///
/// Boxed so `Result<_, AppError>` stays one pointer wide on the happy path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct AppError(Box<ErrorBody>);

/// The fields of the structured error (CLI Standard exit-codes §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorBody {
    pub code: &'static str,
    pub exit_code: u8,
    pub message: String,
    pub hint: String,
    pub timestamp: String,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub docs_url: Option<&'static str>,
}

impl AppError {
    pub fn new(
        code: &'static str,
        exit_code: u8,
        message: impl Into<String>,
        hint: impl Into<String>,
        command: &str,
    ) -> Self {
        Self(Box::new(ErrorBody {
            code,
            exit_code,
            message: message.into(),
            hint: hint.into(),
            timestamp: timestamp(),
            command: command.to_owned(),
            docs_url: Some("https://Telltale.SpacecraftSoftware.org/"),
        }))
    }

    /// The stable `error.code`, such as `INVALID_ARGUMENT`.
    #[cfg(test)]
    pub fn code(&self) -> &'static str {
        self.0.code
    }

    /// The process exit code this error exits with.
    pub fn exit_code(&self) -> u8 {
        self.0.exit_code
    }

    /// Writes the error to stderr. Errors bypass the severity floor.
    pub fn emit(&self, profile: &Profile) {
        #[derive(Serialize)]
        struct Wrapper<'a> {
            error: &'a AppError,
        }

        let line = if profile.format.is_machine() {
            serde_json::to_string(&Wrapper { error: self })
                .unwrap_or_else(|_| fallback_error_json(self.0.exit_code))
        } else {
            format!(
                "{} {}\n  hint: {}",
                Severity::Error.tag(),
                self.0.message,
                self.0.hint
            )
        };
        write_stderr(&line);
    }
}

impl Display for AppError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}): {}",
            self.0.code, self.0.exit_code, self.0.message
        )
    }
}

impl std::error::Error for AppError {}

/// A non-error diagnostic (`warn`, `ok` or `info`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub timestamp: String,
    pub command: String,
}

impl Diagnostic {
    pub fn new(
        severity: Severity,
        code: &'static str,
        message: impl Into<String>,
        command: &str,
    ) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            hint: None,
            reason: None,
            timestamp: timestamp(),
            command: command.to_owned(),
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Writes the diagnostic to stderr when its severity passes the floor.
    pub fn emit(&self, profile: &Profile) {
        #[derive(Serialize)]
        struct Wrapper<'a> {
            diagnostic: &'a Diagnostic,
        }

        if self.severity > profile.severity_floor {
            return;
        }
        let line = if profile.format.is_machine() {
            match serde_json::to_string(&Wrapper { diagnostic: self }) {
                Ok(line) => line,
                Err(_) => return,
            }
        } else {
            let mut text = format!("{} {}", self.severity.tag(), self.message);
            if let Some(reason) = &self.reason {
                let _ = write!(text, " ({reason})");
            }
            if let Some(hint) = &self.hint {
                let _ = write!(text, "\n  hint: {hint}");
            }
            text
        };
        write_stderr(&line);
    }
}

/// A hand-written error object for the impossible case where serializing
/// the real one fails, so machine mode still gets valid JSON.
fn fallback_error_json(exit_code: u8) -> String {
    format!(
        r#"{{"error":{{"code":"INTERNAL_ERROR","exit_code":{exit_code},"message":"error serialization failed","hint":"telltale describe --json","timestamp":"{}","command":"telltale"}}}}"#,
        timestamp()
    )
}

fn write_stderr(line: &str) {
    let mut stderr = std::io::stderr().lock();
    // Nothing more can be done if stderr itself is gone.
    let _ = writeln!(stderr, "{line}");
    let _ = stderr.flush();
}
