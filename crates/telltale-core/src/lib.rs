// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session detection core for Telltale.
//!
//! Telltale answers one question: which display protocol does the current
//! graphical session run on? The answer is one of four [`SessionState`]s:
//! `wayland`, `wayland_xwayland`, `x11` or `unknown`.
//!
//! # How the answer is reached
//!
//! The crate **probes what is actually reachable** (the Wayland socket, the X
//! display socket and, only when no Wayland socket is reachable, the X server
//! itself), classifies the outcome with the pure function [`classify`], and
//! then **corroborates** the result against what the session claims about
//! itself (logind's `Session.Type` and `XDG_SESSION_TYPE`). The claims never
//! decide the state; a disagreement only sets [`Detection::conflict`], so a
//! wrong answer never looks like a right one.
//!
//! Two invariants hold for every call to [`detect`]:
//!
//! - No connection is opened to an X server while a Wayland socket is
//!   reachable, so looking cannot start an on-demand XWayland.
//! - A `DISPLAY` that names a host (for example an SSH-forwarded
//!   `localhost:10.0`) is treated as no X display and is never connected to.
//!
//! # Examples
//!
//! ```no_run
//! use telltale_core::{detect, SystemProbes};
//!
//! let detection = detect(&SystemProbes::new());
//! println!("{} (decided by {})", detection.state, detection.decided_by);
//! ```

mod classify;
mod desktop;
mod detect;
mod display;
mod error;
mod logind;
mod probes;
mod state;
mod wayland;
mod x11;

pub use classify::{ProbeOutcome, XServer, classify};
pub use desktop::desktop_slug;
pub use detect::{DecidedBy, Detection, SourceReport, detect};
pub use display::{LocalDisplay, XDisplay};
pub use error::ProbeError;
pub use probes::{Probes, SystemProbes};
pub use state::SessionState;

// Rust guideline compliant 2026-05-18
