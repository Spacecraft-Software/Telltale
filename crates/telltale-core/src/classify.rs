// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The classifier: a pure function from probe outcomes to a state.

use crate::state::SessionState;

/// What the X server probe found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XServer {
    /// The server was not contacted, because a Wayland socket is reachable.
    NotProbed,
    /// No local server could be reached.
    Unreachable,
    /// A server answered and advertises the `XWAYLAND` extension.
    Xwayland,
    /// A server answered and does not advertise the `XWAYLAND` extension.
    Xorg,
}

/// The outcome of every probe, as input to [`classify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProbeOutcome {
    /// A Wayland compositor answered on the socket named by `WAYLAND_DISPLAY`.
    pub wayland_reachable: bool,
    /// The socket for the local display named by `DISPLAY` exists.
    pub x_socket_present: bool,
    /// The result of contacting the X server.
    pub x_server: XServer,
}

/// Classifies probe outcomes into exactly one [`SessionState`].
///
/// This is the PRD §5.2 truth table:
///
/// | Wayland reachable | X socket | X server   | State              |
/// |-------------------|----------|------------|--------------------|
/// | yes               | no       | any        | `wayland`          |
/// | yes               | yes      | any        | `wayland_xwayland` |
/// | no                | any      | `Xwayland` | `wayland_xwayland` |
/// | no                | any      | `Xorg`     | `x11`              |
/// | no                | any      | otherwise  | `unknown`          |
///
/// The function is total: every combination yields a state (TLT-SRS-025).
#[must_use]
pub const fn classify(outcome: ProbeOutcome) -> SessionState {
    match (
        outcome.wayland_reachable,
        outcome.x_socket_present,
        outcome.x_server,
    ) {
        (true, false, _) => SessionState::Wayland,
        (true, true, _) | (false, _, XServer::Xwayland) => SessionState::WaylandXwayland,
        (false, _, XServer::Xorg) => SessionState::X11,
        (false, _, XServer::NotProbed | XServer::Unreachable) => SessionState::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVERS: [XServer; 4] = [
        XServer::NotProbed,
        XServer::Unreachable,
        XServer::Xwayland,
        XServer::Xorg,
    ];

    fn outcome(wayland_reachable: bool, x_socket_present: bool, x_server: XServer) -> ProbeOutcome {
        ProbeOutcome {
            wayland_reachable,
            x_socket_present,
            x_server,
        }
    }

    // TLT-SRS-020
    #[test]
    fn row_1_wayland_without_x_socket() {
        assert_eq!(
            classify(outcome(true, false, XServer::NotProbed)),
            SessionState::Wayland
        );
    }

    // TLT-SRS-021
    #[test]
    fn row_2_wayland_with_x_socket() {
        assert_eq!(
            classify(outcome(true, true, XServer::NotProbed)),
            SessionState::WaylandXwayland
        );
    }

    // TLT-SRS-022
    #[test]
    fn row_3_x_server_advertises_xwayland() {
        assert_eq!(
            classify(outcome(false, true, XServer::Xwayland)),
            SessionState::WaylandXwayland
        );
    }

    // TLT-SRS-023
    #[test]
    fn row_4_plain_x_server() {
        assert_eq!(
            classify(outcome(false, true, XServer::Xorg)),
            SessionState::X11
        );
    }

    // TLT-SRS-024
    #[test]
    fn row_5_nothing_reachable() {
        assert_eq!(
            classify(outcome(false, false, XServer::Unreachable)),
            SessionState::Unknown
        );
    }

    // TLT-SRS-025: exhaustive enumeration of the probe-outcome space.
    #[test]
    fn classification_is_total_and_matches_the_table() {
        for wayland in [false, true] {
            for socket in [false, true] {
                for server in SERVERS {
                    let state = classify(outcome(wayland, socket, server));
                    let expected = if wayland {
                        if socket {
                            SessionState::WaylandXwayland
                        } else {
                            SessionState::Wayland
                        }
                    } else {
                        match server {
                            XServer::Xwayland => SessionState::WaylandXwayland,
                            XServer::Xorg => SessionState::X11,
                            XServer::NotProbed | XServer::Unreachable => SessionState::Unknown,
                        }
                    };
                    assert_eq!(state, expected, "{wayland} {socket} {server:?}");
                }
            }
        }
    }
}
