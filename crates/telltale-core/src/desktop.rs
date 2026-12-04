// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The informational desktop identity (TLT-SRS-034).

/// Longest slug kept. Desktop names are short (`gnome`, `kde`, `niri`); the
/// cap stops a hostile environment value from inflating every output line.
const MAX_SLUG_LEN: usize = 32;

/// Derives a lowercase desktop slug such as `niri`, `gnome` or `kde`.
///
/// Sources, in order: the first entry of `XDG_CURRENT_DESKTOP`, the last path
/// component of `DESKTOP_SESSION`, then compositor IPC variables
/// (`NIRI_SOCKET` ⇒ `niri`, `MARGO_SOCKET` ⇒ `margo`). Returns `unknown` when
/// none gives a usable value.
///
/// `lookup` returns the value of an environment variable, or `None` when it
/// is unset or not valid UTF-8.
///
/// The slug is informational only. It never affects the session state or the
/// conflict flag.
#[must_use]
pub fn desktop_slug(lookup: impl Fn(&str) -> Option<String>) -> String {
    let from_current = lookup("XDG_CURRENT_DESKTOP").and_then(|v| v.split(':').find_map(sanitize));
    let from_session =
        || lookup("DESKTOP_SESSION").and_then(|v| v.rsplit('/').next().and_then(sanitize));
    let from_ipc = || {
        [("NIRI_SOCKET", "niri"), ("MARGO_SOCKET", "margo")]
            .into_iter()
            .find(|(var, _)| lookup(var).is_some_and(|v| !v.is_empty()))
            .map(|(_, slug)| slug.to_owned())
    };
    from_current
        .or_else(from_session)
        .or_else(from_ipc)
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Lowercases and keeps only `[a-z0-9_-]`; returns `None` when nothing is left.
fn sanitize(raw: &str) -> Option<String> {
    let slug: String = raw
        .chars()
        .filter_map(|c| {
            let c = c.to_ascii_lowercase();
            (c.is_ascii_alphanumeric() || c == '-' || c == '_').then_some(c)
        })
        .take(MAX_SLUG_LEN)
        .collect();
    (!slug.is_empty()).then_some(slug)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn slug(vars: &[(&str, &str)]) -> String {
        let map: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        desktop_slug(|name| map.get(name).cloned())
    }

    #[test]
    fn first_entry_of_current_desktop_wins() {
        assert_eq!(slug(&[("XDG_CURRENT_DESKTOP", "KDE")]), "kde");
        assert_eq!(slug(&[("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")]), "ubuntu");
        assert_eq!(
            slug(&[("XDG_CURRENT_DESKTOP", "niri"), ("NIRI_SOCKET", "/run/x")]),
            "niri"
        );
    }

    #[test]
    fn falls_back_through_the_sources() {
        assert_eq!(
            slug(&[("DESKTOP_SESSION", "/usr/share/xsessions/LeftWM")]),
            "leftwm"
        );
        assert_eq!(slug(&[("NIRI_SOCKET", "/run/user/1000/niri.sock")]), "niri");
        assert_eq!(slug(&[("MARGO_SOCKET", "/run/user/1000/margo")]), "margo");
        assert_eq!(slug(&[]), "unknown");
    }

    #[test]
    fn hostile_values_are_sanitized_and_bounded() {
        assert_eq!(
            slug(&[("XDG_CURRENT_DESKTOP", "\u{1b}[31m;rm -rf")]),
            "31mrm-rf"
        );
        assert_eq!(slug(&[("XDG_CURRENT_DESKTOP", "::")]), "unknown");
        let long = "a".repeat(500);
        assert_eq!(slug(&[("XDG_CURRENT_DESKTOP", &long)]).len(), MAX_SLUG_LEN);
    }
}
