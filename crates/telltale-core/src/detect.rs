// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Detection: probe, classify, corroborate.

use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::Path;

use serde::Serialize;

use crate::classify::{ProbeOutcome, XServer, classify};
use crate::desktop::desktop_slug;
use crate::display::XDisplay;
use crate::probes::Probes;
use crate::state::{Claim, SessionState};
use crate::wayland;

/// The source that decided the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    /// A compositor answered on the Wayland socket (truth-table rows 1–2).
    WaylandSocket,
    /// The X server answered the extension query (rows 3–4).
    XServer,
    /// No display server was reachable (row 5).
    NoDisplay,
}

impl DecidedBy {
    /// Returns the stable slug for this source.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WaylandSocket => "wayland_socket",
            Self::XServer => "x_server",
            Self::NoDisplay => "no_display",
        }
    }
}

impl Display for DecidedBy {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What one probe or corroborator reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceReport {
    /// Stable source name, such as `wayland_socket` or `logind_type`.
    pub name: &'static str,
    /// What the source reported, such as `reachable` or `wayland`.
    pub value: String,
    /// Why the source is unavailable, or another explanation of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// `true` when this corroborator's claim disagrees with the state.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub disagrees: bool,
}

impl SourceReport {
    fn new(name: &'static str, value: impl Into<String>) -> Self {
        Self {
            name,
            value: value.into(),
            detail: None,
            disagrees: false,
        }
    }

    fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The result of one detection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detection {
    /// The classified session state.
    pub state: SessionState,
    /// The source that decided the state.
    pub decided_by: DecidedBy,
    /// `true` when a corroborator claims a session type that disagrees with
    /// [`Detection::state`].
    pub conflict: bool,
    /// The informational desktop slug, such as `niri` or `kde`.
    pub desktop: String,
    /// The `WAYLAND_DISPLAY` value, when set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wayland_display: Option<String>,
    /// The `DISPLAY` value, when set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_display: Option<String>,
    /// Every consulted source and its value, probes first.
    pub sources: Vec<SourceReport>,
}

impl Detection {
    /// Returns the corroborators whose claims disagree with the state.
    pub fn conflicting_sources(&self) -> impl Iterator<Item = &SourceReport> {
        self.sources.iter().filter(|s| s.disagrees)
    }
}

/// Detects the session state using `probes`.
///
/// Never fails and never panics: a failing source is recorded as
/// unavailable, with its error text, and detection continues (TLT-SRS-031,
/// TLT-SRS-032). No X server is contacted while a Wayland socket is
/// reachable (TLT-SRS-026), and a remote `DISPLAY` is never contacted
/// (TLT-SRS-035).
#[must_use]
pub fn detect(probes: &impl Probes) -> Detection {
    let mut sources = Vec::with_capacity(5);

    let wayland_name = probes.env("WAYLAND_DISPLAY");
    let wayland_reachable = probe_wayland(probes, wayland_name.as_deref(), &mut sources);

    let display_var = probes.env("DISPLAY");
    let x_display = parse_display(display_var.as_ref());
    let x_socket_present = probe_x_socket(probes, &x_display, &mut sources);

    let x_server = if wayland_reachable {
        sources.push(
            SourceReport::new("x_server", "not_probed")
                .with_detail("a Wayland socket is reachable; contacting X could start XWayland"),
        );
        XServer::NotProbed
    } else {
        probe_x_server(probes, &x_display, x_socket_present, &mut sources)
    };

    let outcome = ProbeOutcome {
        wayland_reachable,
        x_socket_present,
        x_server,
    };
    let state = classify(outcome);
    let decided_by = decided_by(outcome);

    corroborate_logind(probes, state, &mut sources);
    corroborate_env(probes, state, &mut sources);
    let conflict = sources.iter().any(|s| s.disagrees);

    Detection {
        state,
        decided_by,
        conflict,
        desktop: desktop_slug(|name| probes.env(name).and_then(|v| v.into_string().ok())),
        wayland_display: wayland_name.map(lossy),
        x_display: display_var.map(lossy),
        sources,
    }
}

fn probe_wayland(
    probes: &impl Probes,
    name: Option<&std::ffi::OsStr>,
    sources: &mut Vec<SourceReport>,
) -> bool {
    let runtime_dir = probes.env("XDG_RUNTIME_DIR");
    let Some(path) =
        wayland::socket_path(name.map(Path::new), runtime_dir.as_deref().map(Path::new))
    else {
        let report = if name.is_some_and(|n| !n.is_empty()) {
            SourceReport::new("wayland_socket", "unset").with_detail("XDG_RUNTIME_DIR is unset")
        } else {
            SourceReport::new("wayland_socket", "unset")
        };
        sources.push(report);
        return false;
    };
    match probes.wayland_round_trip(&path) {
        Ok(()) => {
            sources.push(SourceReport::new("wayland_socket", "reachable"));
            true
        }
        Err(error) => {
            sources.push(
                SourceReport::new("wayland_socket", "unreachable").with_detail(error.to_string()),
            );
            false
        }
    }
}

fn parse_display(value: Option<&OsString>) -> XDisplay {
    match value {
        None => XDisplay::Unset,
        Some(v) => match v.to_str() {
            Some(text) => XDisplay::parse(Some(text)),
            // Not valid UTF-8, so not one of the local forms.
            None => XDisplay::Remote(v.to_string_lossy().into_owned()),
        },
    }
}

fn probe_x_socket(
    probes: &impl Probes,
    display: &XDisplay,
    sources: &mut Vec<SourceReport>,
) -> bool {
    match display {
        XDisplay::Unset => {
            sources.push(SourceReport::new("x_socket", "unset"));
            false
        }
        XDisplay::Remote(_) => {
            sources.push(SourceReport::new("x_socket", "remote").with_detail(
                "DISPLAY names another host or an unknown form; it is never contacted",
            ));
            false
        }
        XDisplay::Local(local) => {
            let present = probes.x_socket_present(*local);
            sources.push(SourceReport::new(
                "x_socket",
                if present { "present" } else { "absent" },
            ));
            present
        }
    }
}

fn probe_x_server(
    probes: &impl Probes,
    display: &XDisplay,
    socket_present: bool,
    sources: &mut Vec<SourceReport>,
) -> XServer {
    let XDisplay::Local(local) = display else {
        sources
            .push(SourceReport::new("x_server", "unreachable").with_detail("no local X display"));
        return XServer::Unreachable;
    };
    if !socket_present {
        sources.push(SourceReport::new("x_server", "unreachable").with_detail("no X socket"));
        return XServer::Unreachable;
    }
    match probes.x_server_is_xwayland(*local) {
        Ok(true) => {
            sources.push(SourceReport::new("x_server", "xwayland"));
            XServer::Xwayland
        }
        Ok(false) => {
            sources.push(SourceReport::new("x_server", "xorg"));
            XServer::Xorg
        }
        Err(error) => {
            sources
                .push(SourceReport::new("x_server", "unreachable").with_detail(error.to_string()));
            XServer::Unreachable
        }
    }
}

const fn decided_by(outcome: ProbeOutcome) -> DecidedBy {
    match (outcome.wayland_reachable, outcome.x_server) {
        (true, _) => DecidedBy::WaylandSocket,
        (false, XServer::Xwayland | XServer::Xorg) => DecidedBy::XServer,
        (false, XServer::NotProbed | XServer::Unreachable) => DecidedBy::NoDisplay,
    }
}

/// Adds a corroborator's report, flagging it when its claim disagrees.
fn push_claim(
    sources: &mut Vec<SourceReport>,
    name: &'static str,
    value: String,
    state: SessionState,
) {
    let disagrees = Claim::parse(&value).is_some_and(|claim| !state.agrees_with(claim));
    let mut report = SourceReport::new(name, value);
    report.disagrees = disagrees;
    sources.push(report);
}

fn corroborate_logind(probes: &impl Probes, state: SessionState, sources: &mut Vec<SourceReport>) {
    let session_id = probes
        .env("XDG_SESSION_ID")
        .and_then(|v| v.into_string().ok());
    match probes.logind_session_type(session_id.as_deref()) {
        Ok(value) => push_claim(sources, "logind_type", value, state),
        Err(error) => sources
            .push(SourceReport::new("logind_type", "unavailable").with_detail(error.to_string())),
    }
}

fn corroborate_env(probes: &impl Probes, state: SessionState, sources: &mut Vec<SourceReport>) {
    match probes.env("XDG_SESSION_TYPE") {
        Some(value) => push_claim(sources, "xdg_session_type", lossy(value), state),
        None => sources.push(SourceReport::new("xdg_session_type", "unset")),
    }
}

fn lossy(value: OsString) -> String {
    value
        .into_string()
        .unwrap_or_else(|v| v.to_string_lossy().into_owned())
}
