// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parsing of the X11 `DISPLAY` variable (TLT-SRS-035).

use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

/// Directory in which X servers create their listening sockets.
///
/// Fixed by the X.Org server and by Xwayland; `xwayland-satellite` uses the
/// same location. Changing it would make every local display look absent.
const X11_SOCKET_DIR: &str = "/tmp/.X11-unix";

/// A local X display, written `:N`, `:N.S`, `unix:N` or `unix:N.S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalDisplay {
    number: u16,
    screen: u16,
}

impl LocalDisplay {
    /// Creates a local display with the given display and screen numbers.
    #[must_use]
    pub const fn new(number: u16, screen: u16) -> Self {
        Self { number, screen }
    }

    /// Returns the display number (`N` in `:N`).
    #[must_use]
    pub const fn number(self) -> u16 {
        self.number
    }

    /// Returns the screen number (`S` in `:N.S`, zero when absent).
    #[must_use]
    pub const fn screen(self) -> u16 {
        self.screen
    }

    /// Returns the filesystem path of this display's listening socket.
    #[must_use]
    pub fn socket_path(self) -> PathBuf {
        PathBuf::from(format!("{X11_SOCKET_DIR}/X{}", self.number))
    }
}

impl Display for LocalDisplay {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, ":{}", self.number)?;
        if self.screen != 0 {
            write!(f, ".{}", self.screen)?;
        }
        Ok(())
    }
}

/// The interpretation of a `DISPLAY` value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum XDisplay {
    /// `DISPLAY` is unset or empty.
    Unset,
    /// A display on this machine, reachable over a local socket.
    Local(LocalDisplay),
    /// Any other value: a display on another host, a TCP display, or text
    /// that does not parse. Telltale never connects to it.
    Remote(String),
}

impl XDisplay {
    /// Interprets a `DISPLAY` value.
    ///
    /// Only the forms `:N`, `:N.S`, `unix:N` and `unix:N.S` are local. Every
    /// other non-empty value is [`XDisplay::Remote`], including values that do
    /// not parse at all, so that nothing unexpected is ever connected to.
    #[must_use]
    pub fn parse(value: Option<&str>) -> Self {
        let Some(value) = value.filter(|v| !v.is_empty()) else {
            return Self::Unset;
        };
        let rest = value
            .strip_prefix("unix:")
            .or_else(|| value.strip_prefix(':'));
        rest.and_then(parse_number_and_screen)
            .map_or_else(|| Self::Remote(value.to_owned()), Self::Local)
    }
}

/// Parses `N` or `N.S`, where both are decimal numbers that fit in `u16`.
fn parse_number_and_screen(text: &str) -> Option<LocalDisplay> {
    let (number, screen) = match text.split_once('.') {
        Some((number, screen)) => (number, Some(screen)),
        None => (text, None),
    };
    let number = parse_decimal(number)?;
    let screen = match screen {
        Some(screen) => parse_decimal(screen)?,
        None => 0,
    };
    Some(LocalDisplay::new(number, screen))
}

/// Parses a non-empty run of ASCII digits. Rejects signs and whitespace,
/// which `str::parse` would partly accept.
fn parse_decimal(text: &str) -> Option<u16> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(number: u16, screen: u16) -> XDisplay {
        XDisplay::Local(LocalDisplay::new(number, screen))
    }

    #[test]
    fn local_forms() {
        assert_eq!(XDisplay::parse(Some(":0")), local(0, 0));
        assert_eq!(XDisplay::parse(Some(":1.2")), local(1, 2));
        assert_eq!(XDisplay::parse(Some("unix:3")), local(3, 0));
        assert_eq!(XDisplay::parse(Some("unix:3.1")), local(3, 1));
    }

    #[test]
    fn unset_forms() {
        assert_eq!(XDisplay::parse(None), XDisplay::Unset);
        assert_eq!(XDisplay::parse(Some("")), XDisplay::Unset);
    }

    #[test]
    fn remote_and_malformed_forms_are_never_local() {
        for value in [
            "localhost:10.0",
            "host:0",
            "[::1]:0",
            "127.0.0.1:0",
            "tcp/localhost:0",
            "unix",
            ":",
            ":x",
            ":0.",
            ":+1",
            ": 1",
            ":99999",
            "/tmp/launch-abc/org.xquartz:0",
        ] {
            assert_eq!(
                XDisplay::parse(Some(value)),
                XDisplay::Remote(value.to_owned()),
                "{value:?} must be remote"
            );
        }
    }

    #[test]
    fn socket_path_uses_display_number() {
        assert_eq!(
            LocalDisplay::new(7, 1).socket_path(),
            PathBuf::from("/tmp/.X11-unix/X7")
        );
    }

    #[test]
    fn display_round_trips() {
        assert_eq!(LocalDisplay::new(0, 0).to_string(), ":0");
        assert_eq!(LocalDisplay::new(2, 1).to_string(), ":2.1");
    }
}
