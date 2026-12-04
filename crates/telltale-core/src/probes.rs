// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The I/O seam: every system call detection makes goes through [`Probes`].

use std::ffi::OsString;
use std::path::Path;

use crate::display::LocalDisplay;
use crate::error::ProbeError;
use crate::{logind, wayland, x11};

/// Everything [`detect`](crate::detect) needs from the outside world.
///
/// [`SystemProbes`] talks to the real system. Tests supply their own
/// implementation, so every row of the truth table and every failure mode can
/// be exercised without a display server (M-MOCKABLE-SYSCALLS).
pub trait Probes {
    /// Returns the value of environment variable `name`, if set.
    fn env(&self, name: &str) -> Option<OsString>;

    /// Completes one Wayland round trip over the socket at `socket`.
    ///
    /// # Errors
    ///
    /// Returns an error when nothing listens there or no compositor answers.
    fn wayland_round_trip(&self, socket: &Path) -> Result<(), ProbeError>;

    /// Returns `true` when the listening socket of `display` exists.
    /// Must not connect to it.
    fn x_socket_present(&self, display: LocalDisplay) -> bool;

    /// Connects to the X server of `display` and reports whether it
    /// advertises the `XWAYLAND` extension.
    ///
    /// # Errors
    ///
    /// Returns an error when the server cannot be reached or does not answer.
    fn x_server_is_xwayland(&self, display: LocalDisplay) -> Result<bool, ProbeError>;

    /// Returns logind's `Session.Type` for `session_id`, or for the caller's
    /// session when `session_id` is `None`.
    ///
    /// # Errors
    ///
    /// Returns an error when the system bus or logind is unavailable.
    fn logind_session_type(&self, session_id: Option<&str>) -> Result<String, ProbeError>;
}

/// [`Probes`] backed by the real environment, sockets and system bus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemProbes;

impl SystemProbes {
    /// Creates probes that talk to the running system.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Probes for SystemProbes {
    fn env(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn wayland_round_trip(&self, socket: &Path) -> Result<(), ProbeError> {
        wayland::probe(socket)
    }

    fn x_socket_present(&self, display: LocalDisplay) -> bool {
        x11::socket_present(display)
    }

    fn x_server_is_xwayland(&self, display: LocalDisplay) -> Result<bool, ProbeError> {
        x11::query_xwayland(display)
    }

    fn logind_session_type(&self, session_id: Option<&str>) -> Result<String, ProbeError> {
        logind::session_type(session_id)
    }
}
