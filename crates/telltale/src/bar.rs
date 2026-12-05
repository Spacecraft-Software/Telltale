// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale bar watch`: a line protocol for status bars (M4).
//!
//! One line at start-up and one after each re-classification, and none at
//! any other time (TLT-SRS-093). Re-classification happens on `SIGHUP`.
//! The main thread blocks on signals, so an idle `bar watch` never wakes.

use std::io::Write;

use serde_json::json;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use telltale_core::{Detection, SessionState, SystemProbes, detect};
use telltale_theme::{Palette, Resolved, Rgb, palette};

use crate::cli::BarStyle;
use crate::diag::{AppError, exit};
use crate::tray::{decided_words, state_words};

/// Short bar text for a state.
const fn label(state: SessionState) -> &'static str {
    match state {
        SessionState::Wayland => "Wayland",
        SessionState::WaylandXwayland => "Wayland+X",
        SessionState::X11 => "X11",
        SessionState::Unknown => "Unknown",
    }
}

/// The tooltip text: state, deciding source, desktop and any conflicts.
fn tooltip(detection: &Detection) -> String {
    let mut lines = vec![
        state_words(detection.state).to_owned(),
        format!("Decided by {}", decided_words(detection.decided_by)),
        format!("Desktop: {}", detection.desktop),
    ];
    for source in detection.conflicting_sources() {
        lines.push(format!(
            "Conflict: {} reports {}",
            source.name, source.value
        ));
    }
    lines.join("\n")
}

/// A Waybar custom-module line (TLT-SRS-090).
fn waybar(detection: &Detection) -> String {
    let slug = detection.state.as_str();
    let class = if detection.conflict {
        json!([slug, "conflict"])
    } else {
        json!(slug)
    };
    json!({
        "text": label(detection.state),
        "alt": slug,
        "tooltip": tooltip(detection),
        "class": class,
    })
    .to_string()
}

/// `%{F#rrggbb}` — a Polybar foreground tag for a palette colour.
fn polybar_colour(colour: Rgb) -> String {
    format!("%{{F#{:02x}{:02x}{:02x}}}", colour.r, colour.g, colour.b)
}

/// A Polybar line, coloured from the resolved theme unless `palette` is
/// `None` (the mono theme, selected by `NO_COLOR`) (TLT-SRS-091, -094).
fn polybar(detection: &Detection, palette: Option<&Palette>) -> String {
    let Some(p) = palette else {
        return label(detection.state).to_owned();
    };
    let coloured = |colour: Rgb, text: &str| format!("{}{text}%{{F-}}", polybar_colour(colour));
    match detection.state {
        SessionState::Wayland => coloured(p.accent, "Wayland"),
        SessionState::WaylandXwayland => format!(
            "{}{}",
            coloured(p.accent, "Wayland"),
            coloured(p.warning, "+X")
        ),
        SessionState::X11 => coloured(p.structure, "X11"),
        SessionState::Unknown => coloured(p.foreground, "Unknown"),
    }
}

/// A plain line: the state slug alone (TLT-SRS-092).
fn plain(detection: &Detection) -> String {
    detection.state.as_str().to_owned()
}

/// Renders one line in `style`.
fn line(style: BarStyle, detection: &Detection, palette: Option<&Palette>) -> String {
    match style {
        BarStyle::Waybar => waybar(detection),
        BarStyle::Polybar => polybar(detection, palette),
        BarStyle::Plain => plain(detection),
    }
}

/// Why the watch loop ended.
enum Written {
    Ok,
    ReaderGone,
}

fn write_line(text: &str, command: &str) -> Result<Written, AppError> {
    let mut stdout = std::io::stdout().lock();
    match writeln!(stdout, "{text}").and_then(|()| stdout.flush()) {
        Ok(()) => Ok(Written::Ok),
        // The bar closed the pipe, for example on reload (TLT-SRS-095).
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(Written::ReaderGone),
        Err(e) => Err(AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("could not write the bar line: {e}"),
            "telltale session get --json",
            command,
        )),
    }
}

/// Runs `bar watch` until a terminating signal or the reader goes away.
///
/// # Errors
///
/// `INTERNAL_ERROR` when signal handlers cannot be installed or stdout
/// fails for a reason other than a closed pipe.
pub fn watch(style: BarStyle, theme: &Resolved, command: &str) -> Result<(), AppError> {
    // Install handlers first, so a SIGHUP sent right after start-up is not lost.
    let mut signals = Signals::new([SIGHUP, SIGTERM, SIGINT]).map_err(|e| {
        AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("signal handlers: {e}"),
            "telltale describe --json",
            command,
        )
    })?;
    let colours = if theme.is_mono() {
        None
    } else {
        palette(&theme.theme)
    };

    if let Written::ReaderGone = write_line(
        &line(style, &detect(&SystemProbes::new()), colours),
        command,
    )? {
        return Ok(());
    }
    for signal in signals.forever() {
        if signal != SIGHUP {
            return Ok(());
        }
        if let Written::ReaderGone = write_line(
            &line(style, &detect(&SystemProbes::new()), colours),
            command,
        )? {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use telltale_core::{DecidedBy, SourceReport};

    use super::*;

    fn detection(state: SessionState, conflict: bool) -> Detection {
        let mut sources = Vec::new();
        if conflict {
            sources.push(SourceReport {
                name: "logind_type",
                value: "x11".to_owned(),
                detail: None,
                disagrees: true,
            });
        }
        Detection {
            state,
            decided_by: DecidedBy::WaylandSocket,
            conflict,
            desktop: "niri".to_owned(),
            wayland_display: None,
            x_display: None,
            sources,
        }
    }

    // TLT-SRS-090
    #[test]
    fn waybar_line_has_the_four_fields() {
        let value: serde_json::Value =
            serde_json::from_str(&waybar(&detection(SessionState::WaylandXwayland, false)))
                .unwrap();
        assert_eq!(value["text"], "Wayland+X");
        assert_eq!(value["alt"], "wayland_xwayland");
        assert_eq!(value["class"], "wayland_xwayland");
        assert!(
            value["tooltip"]
                .as_str()
                .unwrap()
                .starts_with("Wayland with XWayland\nDecided by the Wayland socket")
        );
        let conflict: serde_json::Value =
            serde_json::from_str(&waybar(&detection(SessionState::Wayland, true))).unwrap();
        assert_eq!(conflict["class"], json!(["wayland", "conflict"]));
        assert!(
            conflict["tooltip"]
                .as_str()
                .unwrap()
                .contains("Conflict: logind_type reports x11")
        );
        assert!(
            !waybar(&detection(SessionState::X11, false)).contains('\n'),
            "one line"
        );
    }

    // TLT-SRS-091, TLT-SRS-094
    #[test]
    fn polybar_tags_come_from_the_theme_or_are_absent() {
        let p = palette("steelbore").unwrap();
        let line = polybar(&detection(SessionState::X11, false), Some(p));
        assert_eq!(line, format!("{}X11%{{F-}}", polybar_colour(p.structure)));
        let both = polybar(&detection(SessionState::WaylandXwayland, false), Some(p));
        assert!(
            both.contains(&polybar_colour(p.accent)) && both.contains(&polybar_colour(p.warning))
        );
        assert_eq!(polybar(&detection(SessionState::X11, false), None), "X11");
    }

    // TLT-SRS-092
    #[test]
    fn plain_is_the_slug() {
        for state in [
            SessionState::Wayland,
            SessionState::WaylandXwayland,
            SessionState::X11,
            SessionState::Unknown,
        ] {
            assert_eq!(plain(&detection(state, false)), state.as_str());
        }
    }
}
