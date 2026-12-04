// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The four session states.

use std::fmt::{self, Display, Formatter};

use serde::Serialize;

/// The display protocol of the current graphical session.
///
/// The [`Display`] form is the stable slug used in every output format
/// (`wayland`, `wayland_xwayland`, `x11`, `unknown`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// A Wayland session with no X11 compatibility server available.
    Wayland,
    /// A Wayland session with an XWayland display available.
    WaylandXwayland,
    /// An X11 (Xorg) session.
    X11,
    /// No display server could be identified.
    Unknown,
}

impl SessionState {
    /// All four states, in declaration order.
    pub const ALL: [Self; 4] = [
        Self::Wayland,
        Self::WaylandXwayland,
        Self::X11,
        Self::Unknown,
    ];

    /// Returns the stable slug for this state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wayland => "wayland",
            Self::WaylandXwayland => "wayland_xwayland",
            Self::X11 => "x11",
            Self::Unknown => "unknown",
        }
    }

    /// Returns `true` when a session that claims `claim` is consistent with
    /// this state.
    ///
    /// A Wayland claim agrees with both Wayland states; an X11 claim agrees
    /// only with [`SessionState::X11`].
    #[must_use]
    pub(crate) const fn agrees_with(self, claim: Claim) -> bool {
        match claim {
            Claim::Wayland => matches!(self, Self::Wayland | Self::WaylandXwayland),
            Claim::X11 => matches!(self, Self::X11),
        }
    }
}

impl Display for SessionState {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A session type that a corroborating source asserts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Claim {
    Wayland,
    X11,
}

impl Claim {
    /// Parses a corroborator's value. Anything other than `wayland` or `x11`
    /// (for example `tty`, `unspecified`, or an empty value) is no claim.
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "wayland" => Some(Self::Wayland),
            "x11" => Some(Self::X11),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_stable() {
        let slugs: Vec<_> = SessionState::ALL.iter().map(|s| s.as_str()).collect();
        assert_eq!(slugs, ["wayland", "wayland_xwayland", "x11", "unknown"]);
    }

    #[test]
    fn serde_uses_the_slug() {
        for state in SessionState::ALL {
            let json = serde_json::to_string(&state).unwrap();
            assert_eq!(json, format!("\"{state}\""));
        }
    }

    #[test]
    fn claims_parse_strictly() {
        assert_eq!(Claim::parse("wayland"), Some(Claim::Wayland));
        assert_eq!(Claim::parse("x11\n"), Some(Claim::X11));
        assert_eq!(Claim::parse("tty"), None);
        assert_eq!(Claim::parse(""), None);
        assert_eq!(Claim::parse("Wayland"), None);
    }
}
