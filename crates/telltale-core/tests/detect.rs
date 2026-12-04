// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Detection against fake probes: every truth-table row, the corroboration
//! rules, failure handling and the no-X-contact invariants.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use proptest::prelude::*;
use telltale_core::{DecidedBy, Detection, LocalDisplay, ProbeError, Probes, SessionState, detect};

/// Builds an error the way a real probe would, through the public trait.
#[expect(clippy::unwrap_used, reason = "test helper; the path never exists")]
fn probe_error() -> ProbeError {
    telltale_core::SystemProbes::new()
        .wayland_round_trip(Path::new("/nonexistent/telltale-test"))
        .unwrap_err()
}

#[derive(Default)]
struct Fake {
    env: HashMap<String, OsString>,
    compositor: bool,
    x_socket: bool,
    /// `None`: the X server does not answer.
    x_server: Option<bool>,
    /// `None`: logind is unavailable.
    logind: Option<String>,
    wayland_paths: RefCell<Vec<PathBuf>>,
    x_server_calls: RefCell<u32>,
    logind_ids: RefCell<Vec<Option<String>>>,
}

impl Fake {
    fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.insert(name.to_owned(), value.into());
        self
    }

    /// A Wayland session on `wayland-1`, optionally with XWayland on `:0`.
    fn wayland(xwayland: bool) -> Self {
        let mut fake = Self {
            compositor: true,
            x_socket: xwayland,
            ..Self::default()
        }
        .with_env("WAYLAND_DISPLAY", "wayland-1")
        .with_env("XDG_RUNTIME_DIR", "/run/user/1000");
        if xwayland {
            fake = fake.with_env("DISPLAY", ":0");
        }
        fake
    }

    /// No Wayland socket; an X server on `:0`.
    fn x(xwayland: bool) -> Self {
        Self {
            x_socket: true,
            x_server: Some(xwayland),
            ..Self::default()
        }
        .with_env("DISPLAY", ":0")
    }
}

impl Probes for Fake {
    fn env(&self, name: &str) -> Option<OsString> {
        self.env.get(name).cloned()
    }

    fn wayland_round_trip(&self, socket: &Path) -> Result<(), ProbeError> {
        self.wayland_paths.borrow_mut().push(socket.to_path_buf());
        if self.compositor {
            Ok(())
        } else {
            Err(probe_error())
        }
    }

    fn x_socket_present(&self, _display: LocalDisplay) -> bool {
        self.x_socket
    }

    fn x_server_is_xwayland(&self, _display: LocalDisplay) -> Result<bool, ProbeError> {
        *self.x_server_calls.borrow_mut() += 1;
        self.x_server.ok_or_else(probe_error)
    }

    fn logind_session_type(&self, session_id: Option<&str>) -> Result<String, ProbeError> {
        self.logind_ids
            .borrow_mut()
            .push(session_id.map(str::to_owned));
        self.logind.clone().ok_or_else(probe_error)
    }
}

fn source<'a>(detection: &'a Detection, name: &str) -> &'a str {
    &detection
        .sources
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no source {name}"))
        .value
}

// TLT-SRS-020
#[test]
fn row_1_wayland() {
    let fake = Fake::wayland(false);
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::Wayland);
    assert_eq!(d.decided_by, DecidedBy::WaylandSocket);
    assert_eq!(
        fake.wayland_paths.borrow().as_slice(),
        [PathBuf::from("/run/user/1000/wayland-1")]
    );
}

// TLT-SRS-021, TLT-SRS-026
#[test]
fn row_2_wayland_with_xwayland_never_contacts_x() {
    let fake = Fake::wayland(true);
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::WaylandXwayland);
    assert_eq!(*fake.x_server_calls.borrow(), 0);
    assert_eq!(source(&d, "x_server"), "not_probed");
}

// TLT-SRS-022: WAYLAND_DISPLAY stripped, X server is Xwayland.
#[test]
fn row_3_xwayland_server_without_wayland_display() {
    let d = detect(&Fake::x(true));
    assert_eq!(d.state, SessionState::WaylandXwayland);
    assert_eq!(d.decided_by, DecidedBy::XServer);
}

// TLT-SRS-023
#[test]
fn row_4_x11() {
    let fake = Fake::x(false);
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::X11);
    assert_eq!(*fake.x_server_calls.borrow(), 1);
}

// TLT-SRS-024
#[test]
fn row_5_nothing_reachable() {
    let d = detect(&Fake::default());
    assert_eq!(d.state, SessionState::Unknown);
    assert_eq!(d.decided_by, DecidedBy::NoDisplay);
    assert!(!d.conflict);
}

// TLT-SRS-026: a Wayland socket file that does not answer is unreachable, so
// the X server may then be probed.
#[test]
fn dead_wayland_socket_falls_through_to_x() {
    let mut fake = Fake::x(false)
        .with_env("WAYLAND_DISPLAY", "wayland-9")
        .with_env("XDG_RUNTIME_DIR", "/run/user/1000");
    fake.compositor = false;
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::X11);
    assert_eq!(source(&d, "wayland_socket"), "unreachable");
}

// TLT-SRS-027, TLT-SRS-028, TLT-SRS-029
#[test]
fn agreeing_corroborators_raise_no_conflict() {
    let mut fake = Fake::wayland(true).with_env("XDG_SESSION_TYPE", "wayland");
    fake.logind = Some("wayland".to_owned());
    let d = detect(&fake);
    assert!(!d.conflict);
    assert_eq!(source(&d, "logind_type"), "wayland");
    assert_eq!(source(&d, "xdg_session_type"), "wayland");
}

// TLT-SRS-029
#[test]
fn disagreeing_corroborator_raises_conflict_but_never_decides() {
    let mut fake = Fake::wayland(true).with_env("XDG_SESSION_TYPE", "x11");
    fake.logind = Some("wayland".to_owned());
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::WaylandXwayland);
    assert!(d.conflict);
    let names: Vec<_> = d.conflicting_sources().map(|s| s.name).collect();
    assert_eq!(names, ["xdg_session_type"]);
}

// TLT-SRS-029: `tty` and unset are no claim.
#[test]
fn tty_is_no_claim() {
    let mut fake = Fake::x(false).with_env("XDG_SESSION_TYPE", "tty");
    fake.logind = Some("tty".to_owned());
    assert!(!detect(&fake).conflict);
}

#[test]
fn claim_against_unknown_is_a_conflict() {
    let fake = Fake::default().with_env("XDG_SESSION_TYPE", "wayland");
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::Unknown);
    assert!(d.conflict);
}

// TLT-SRS-027: XDG_SESSION_ID is passed to logind when set.
#[test]
fn logind_receives_the_session_id() {
    let fake = Fake::default().with_env("XDG_SESSION_ID", "c2");
    let _ = detect(&fake);
    assert_eq!(fake.logind_ids.borrow().as_slice(), [Some("c2".to_owned())]);
}

// TLT-SRS-031
#[test]
fn failing_sources_are_recorded_not_fatal() {
    let mut fake = Fake::x(true);
    fake.x_server = None;
    let d = detect(&fake);
    assert_eq!(d.state, SessionState::Unknown);
    assert_eq!(source(&d, "x_server"), "unreachable");
    assert_eq!(source(&d, "logind_type"), "unavailable");
    let logind = d.sources.iter().find(|s| s.name == "logind_type").unwrap();
    assert!(logind.detail.is_some());
}

// TLT-SRS-030
#[test]
fn every_source_is_reported_in_order() {
    let d = detect(&Fake::wayland(false));
    let names: Vec<_> = d.sources.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        [
            "wayland_socket",
            "x_socket",
            "x_server",
            "logind_type",
            "xdg_session_type"
        ]
    );
}

// TLT-SRS-035
#[test]
fn remote_display_is_never_contacted() {
    for display in ["localhost:10.0", "host:0", "[::1]:0"] {
        let mut fake = Fake::x(false).with_env("DISPLAY", display);
        fake.x_socket = true;
        let d = detect(&fake);
        assert_eq!(d.state, SessionState::Unknown, "{display}");
        assert_eq!(source(&d, "x_socket"), "remote");
        assert_eq!(*fake.x_server_calls.borrow(), 0, "{display}");
    }
}

// TLT-SRS-034
#[test]
fn desktop_is_informational() {
    let fake = Fake::wayland(false)
        .with_env("XDG_CURRENT_DESKTOP", "niri")
        .with_env("XDG_SESSION_TYPE", "wayland");
    let d = detect(&fake);
    assert_eq!(d.desktop, "niri");
    assert!(!d.conflict);
}

#[test]
fn json_shape_matches_the_prd_example() {
    let mut fake = Fake::wayland(true).with_env("XDG_SESSION_TYPE", "wayland");
    fake.logind = Some("wayland".to_owned());
    let json = serde_json::to_value(detect(&fake)).unwrap();
    assert_eq!(json["state"], "wayland_xwayland");
    assert_eq!(json["decided_by"], "wayland_socket");
    assert_eq!(json["conflict"], false);
    assert_eq!(json["wayland_display"], "wayland-1");
    assert_eq!(json["x_display"], ":0");
    assert!(json["sources"][0].get("disagrees").is_none());
}

fn os(bytes: Vec<u8>) -> OsString {
    OsString::from_vec(bytes)
}

proptest! {
    // TLT-SRS-032: any byte string in any variable, valid UTF-8 or not,
    // yields a detection without panicking.
    #[test]
    fn arbitrary_environment_never_panics(
        wayland in proptest::collection::vec(any::<u8>(), 0..64),
        display in proptest::collection::vec(any::<u8>(), 0..64),
        session in proptest::collection::vec(any::<u8>(), 0..64),
        desktop in proptest::collection::vec(any::<u8>(), 0..64),
        runtime in proptest::collection::vec(any::<u8>(), 0..64),
    ) {
        let mut fake = Fake::default();
        for (name, value) in [
            ("WAYLAND_DISPLAY", wayland),
            ("DISPLAY", display),
            ("XDG_SESSION_TYPE", session),
            ("XDG_CURRENT_DESKTOP", desktop),
            ("XDG_RUNTIME_DIR", runtime),
        ] {
            fake.env.insert(name.to_owned(), os(value));
        }
        let d = detect(&fake);
        prop_assert!(SessionState::ALL.contains(&d.state));
    }
}
