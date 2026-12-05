// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale tray run`: the StatusNotifierItem indicator (M3).
//!
//! # Concurrency
//!
//! One serial event loop on the main thread, fed by a channel. Three helper
//! threads only block and forward: signals (`signal-hook`), loss of the
//! single-instance bus name, and `ksni`'s own D-Bus service thread. A
//! thread pool would buy nothing: the work is one classification per event
//! and the loop is idle otherwise (PRD §5.3). With no `--host-timeout`, no
//! thread wakes up unless an event arrives (TLT-SRS-071).

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Icon, OfflineReason, ToolTip};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use telltale_core::{DecidedBy, Detection, SessionState, SystemProbes, detect};
use telltale_theme::{IconState, IconStyle, Palette, Resolved, SIZES, palette, render};
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use crate::cli::IconStyleArg;
use crate::diag::{AppError, Diagnostic, Severity, exit};
use crate::profile::{Env, Profile};
use crate::theme::{Config, read_portal, resolve_theme};

/// The single-instance name; native frontends take it over (TLT-SRS-083).
pub const BUS_NAME: &str = "org.spacecraftsoftware.Telltale";

/// The tray host's well-known name.
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// Exit code when no D-Bus session bus is reachable (PRD §5.5).
pub const BUS_UNAVAILABLE: u8 = 6;
/// Exit code when no tray host appeared before `--host-timeout` (PRD §5.5).
pub const NO_TRAY_HOST: u8 = 7;
/// Exit code when another instance owns the bus name (CLI Standard §4).
const CONFLICT: u8 = 5;

/// Things the event loop reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Redetect,
    Quit,
    Signal(i32),
    NameLost,
    WatcherOffline,
    WatcherOnline,
}

/// Options of `tray run`.
#[derive(Debug, Clone)]
pub struct Options {
    pub icon_style: Option<IconStyleArg>,
    pub host_timeout: Option<u32>,
    pub theme_flag: Option<String>,
}

/// Runs the tray until quit, a terminating signal, or loss of the bus name.
///
/// # Errors
///
/// `BUS_UNAVAILABLE` (6) without a session bus, `CONFLICT` (5) when another
/// instance runs, `NO_TRAY_HOST` (7) when `--host-timeout` expires.
pub fn run(
    profile: &Profile,
    env: &Env,
    config: &Config,
    options: &Options,
    command: &str,
) -> Result<(), AppError> {
    let bus = zbus::blocking::Connection::session().map_err(|e| {
        AppError::new(
            "BUS_UNAVAILABLE",
            BUS_UNAVAILABLE,
            format!("no D-Bus session bus: {e}"),
            "dbus-run-session -- telltale tray run",
            command,
        )
    })?;
    claim_name(&bus, command)?;

    let (sender, receiver) = mpsc::channel();
    watch_name_loss(&bus, sender.clone());
    watch_signals(sender.clone(), command)?;

    let style = icon_style(options.icon_style, config, profile, command);
    let theme = resolve_theme(
        profile,
        options.theme_flag.as_deref(),
        config,
        env,
        Some(read_portal()),
    );
    report_theme(profile, &theme, command);

    let host_present = has_owner(&bus, WATCHER);
    let deadline = if host_present {
        None
    } else {
        Diagnostic::new(
            Severity::Warn,
            "NO_TRAY_HOST",
            "no StatusNotifierWatcher yet; the icon appears when a tray host starts",
            command,
        )
        .hint("telltale session get")
        .emit(profile);
        options
            .host_timeout
            .map(|s| Instant::now() + Duration::from_secs(u64::from(s)))
    };

    let indicator = Indicator::new(detect(&SystemProbes::new()), &theme, style, sender);
    let handle = indicator.assume_sni_available(true).spawn().map_err(|e| {
        AppError::new(
            "BUS_UNAVAILABLE",
            BUS_UNAVAILABLE,
            format!("tray service: {e}"),
            "telltale describe --json",
            command,
        )
    })?;

    let outcome = event_loop(&receiver, deadline, |event| match event {
        Event::Redetect | Event::Signal(SIGHUP) => {
            let detection = detect(&SystemProbes::new());
            handle.update(|t| t.set_detection(detection));
            Flow::Continue
        }
        Event::WatcherOnline => Flow::HostAppeared,
        Event::WatcherOffline => {
            Diagnostic::new(
                Severity::Warn,
                "TRAY_HOST_LOST",
                "the tray host went away; waiting for it to return",
                command,
            )
            .emit(profile);
            Flow::Continue
        }
        Event::Quit | Event::Signal(_) | Event::NameLost => Flow::Stop,
    });
    // Unregisters the item before exit (TLT-SRS-069).
    handle.shutdown().wait();
    match outcome {
        LoopEnd::Stopped => Ok(()),
        LoopEnd::HostTimeout => Err(AppError::new(
            "NO_TRAY_HOST",
            NO_TRAY_HOST,
            "no StatusNotifierWatcher appeared before --host-timeout",
            "telltale session get",
            command,
        )),
    }
}

enum Flow {
    Continue,
    HostAppeared,
    Stop,
}

enum LoopEnd {
    Stopped,
    HostTimeout,
}

/// The serial event loop. Waits without a timeout unless a host deadline is
/// pending, so the idle daemon never wakes on its own.
fn event_loop(
    receiver: &Receiver<Event>,
    mut deadline: Option<Instant>,
    mut on_event: impl FnMut(Event) -> Flow,
) -> LoopEnd {
    loop {
        let event = match deadline {
            Some(at) => match receiver.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => return LoopEnd::HostTimeout,
                Err(RecvTimeoutError::Disconnected) => return LoopEnd::Stopped,
            },
            None => match receiver.recv() {
                Ok(event) => event,
                Err(_) => return LoopEnd::Stopped,
            },
        };
        match on_event(event) {
            Flow::Continue => {}
            Flow::HostAppeared => deadline = None,
            Flow::Stop => return LoopEnd::Stopped,
        }
    }
}

/// Requests the single-instance name, allowing a native frontend to take it
/// over (TLT-SRS-070, TLT-SRS-083).
fn claim_name(bus: &zbus::blocking::Connection, command: &str) -> Result<(), AppError> {
    let conflict = || {
        AppError::new(
            "CONFLICT",
            CONFLICT,
            format!("another Telltale indicator already owns {BUS_NAME}"),
            format!("busctl --user status {BUS_NAME}"),
            command,
        )
    };
    let dbus = zbus::blocking::fdo::DBusProxy::new(bus).map_err(|e| {
        AppError::new(
            "BUS_UNAVAILABLE",
            BUS_UNAVAILABLE,
            format!("session bus: {e}"),
            "telltale describe --json",
            command,
        )
    })?;
    let name = zbus::names::WellKnownName::try_from(BUS_NAME).map_err(|e| {
        AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("bus name {BUS_NAME}: {e}"),
            "telltale describe --json",
            command,
        )
    })?;
    match dbus.request_name(
        name,
        RequestNameFlags::AllowReplacement | RequestNameFlags::DoNotQueue,
    ) {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(()),
        Ok(RequestNameReply::Exists | RequestNameReply::InQueue) => Err(conflict()),
        Err(e) => Err(AppError::new(
            "BUS_UNAVAILABLE",
            BUS_UNAVAILABLE,
            format!("request {BUS_NAME}: {e}"),
            "telltale describe --json",
            command,
        )),
    }
}

fn has_owner(bus: &zbus::blocking::Connection, name: &str) -> bool {
    let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(bus) else {
        return false;
    };
    zbus::names::BusName::try_from(name)
        .ok()
        .and_then(|n| dbus.name_has_owner(n).ok())
        .unwrap_or(false)
}

/// Forwards loss of the bus name: a native frontend took over (TLT-SRS-083).
fn watch_name_loss(bus: &zbus::blocking::Connection, sender: Sender<Event>) {
    let bus = bus.clone();
    let _ = thread::Builder::new()
        .name("telltale-name".to_owned())
        .spawn(move || {
            let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&bus) else {
                return;
            };
            let Ok(lost) = dbus.receive_name_lost() else {
                return;
            };
            for signal in lost {
                if signal.args().is_ok_and(|a| a.name() == BUS_NAME) {
                    let _ = sender.send(Event::NameLost);
                    return;
                }
            }
        });
}

/// Forwards SIGHUP (re-detect), SIGTERM and SIGINT (quit).
fn watch_signals(sender: Sender<Event>, command: &str) -> Result<(), AppError> {
    let mut signals = Signals::new([SIGHUP, SIGTERM, SIGINT]).map_err(|e| {
        AppError::new(
            "INTERNAL_ERROR",
            exit::GENERAL_FAILURE,
            format!("signal handlers: {e}"),
            "telltale describe --json",
            command,
        )
    })?;
    let _ = thread::Builder::new()
        .name("telltale-signals".to_owned())
        .spawn(move || {
            for signal in signals.forever() {
                if sender.send(Event::Signal(signal)).is_err() {
                    return;
                }
            }
        });
    Ok(())
}

/// `--icon-style`, then `icon_style` in the configuration, then colour.
fn icon_style(
    flag: Option<IconStyleArg>,
    config: &Config,
    profile: &Profile,
    command: &str,
) -> IconStyle {
    let from_flag = flag.map(|f| match f {
        IconStyleArg::Color => IconStyle::Color,
        IconStyleArg::Symbolic => IconStyle::Symbolic,
        IconStyleArg::Mono => IconStyle::Mono,
    });
    from_flag
        .or_else(|| match config.icon_style.as_deref() {
            None => None,
            Some("color") => Some(IconStyle::Color),
            Some("symbolic") => Some(IconStyle::Symbolic),
            Some("mono") => Some(IconStyle::Mono),
            Some(other) => {
                Diagnostic::new(
                    Severity::Warn,
                    "CONFIG_VALUE",
                    format!("unknown icon_style {other:?}; using color"),
                    command,
                )
                .emit(profile);
                None
            }
        })
        .unwrap_or_default()
}

/// Reports the resolved theme under `--verbose` (TLT-SRS-053).
pub fn report_theme(profile: &Profile, theme: &Resolved, command: &str) {
    Diagnostic::new(
        Severity::Info,
        "THEME",
        format!(
            "theme {} (base {} from {}, variant from {})",
            theme.theme, theme.base, theme.base_source, theme.variant_source
        ),
        command,
    )
    .emit(profile);
}

/// The session state in words (TLT-SRS-062).
pub const fn state_words(state: SessionState) -> &'static str {
    match state {
        SessionState::Wayland => "Wayland",
        SessionState::WaylandXwayland => "Wayland with XWayland",
        SessionState::X11 => "X11",
        SessionState::Unknown => "Unknown session",
    }
}

pub const fn decided_words(decided_by: DecidedBy) -> &'static str {
    match decided_by {
        DecidedBy::WaylandSocket => "the Wayland socket",
        DecidedBy::XServer => "the X server",
        DecidedBy::NoDisplay => "no reachable display",
    }
}

const fn icon_state(state: SessionState) -> IconState {
    match state {
        SessionState::Wayland => IconState::Wayland,
        SessionState::WaylandXwayland => IconState::WaylandXwayland,
        SessionState::X11 => IconState::X11,
        SessionState::Unknown => IconState::Unknown,
    }
}

/// The StatusNotifierItem.
struct Indicator {
    detection: Detection,
    palette: Palette,
    style: IconStyle,
    icons: Vec<Icon>,
    sender: Sender<Event>,
}

impl Indicator {
    fn new(
        detection: Detection,
        theme: &Resolved,
        style: IconStyle,
        sender: Sender<Event>,
    ) -> Self {
        // The mono theme has no colours of its own: draw single-colour glyphs
        // from the base palette (§11.1.1).
        let (palette, style) = if theme.is_mono() {
            (palette(&theme.base), IconStyle::Mono)
        } else {
            (palette(&theme.theme), style)
        };
        let palette = palette
            .or_else(|| telltale_theme::palette(telltale_theme::DEFAULT_THEME))
            .copied();
        let mut indicator = Self {
            detection,
            palette: palette.unwrap_or_else(fallback_palette),
            style,
            icons: Vec::new(),
            sender,
        };
        indicator.render_icons();
        indicator
    }

    fn set_detection(&mut self, detection: Detection) {
        self.detection = detection;
        self.render_icons();
    }

    fn render_icons(&mut self) {
        let state = icon_state(self.detection.state);
        self.icons = SIZES
            .iter()
            .filter_map(|&size| render(state, self.style, &self.palette, size))
            .map(|image| Icon {
                width: i32::try_from(image.width).unwrap_or(0),
                height: i32::try_from(image.height).unwrap_or(0),
                data: image.argb,
            })
            .collect();
    }

    fn words(&self) -> &'static str {
        state_words(self.detection.state)
    }
}

/// Never reached: the default theme is compiled in. Kept so a broken build
/// table degrades to an empty icon rather than a panic.
fn fallback_palette() -> Palette {
    let zero = telltale_theme::Rgb::new(0, 0, 0);
    Palette {
        background: zero,
        surface: zero,
        surface_alt: zero,
        foreground: zero,
        accent: zero,
        structure: zero,
        success: zero,
        error: zero,
        warning: zero,
        focus: zero,
        border: zero,
    }
}

impl ksni::Tray for Indicator {
    fn id(&self) -> String {
        "telltale".to_owned()
    }

    fn title(&self) -> String {
        format!("Telltale: {}", self.words())
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.icons.clone()
    }

    fn icon_accessible_desc(&self) -> String {
        // TLT-SRS-082
        format!("Session: {}", self.words())
    }

    fn tool_tip(&self) -> ToolTip {
        let mut lines = vec![
            format!("Decided by {}", decided_words(self.detection.decided_by)),
            format!("Desktop: {}", self.detection.desktop),
        ];
        // TLT-SRS-063: doubt is shown, source by source.
        for source in self.detection.conflicting_sources() {
            lines.push(format!(
                "Conflict: {} reports {}",
                source.name, source.value
            ));
        }
        ToolTip {
            title: self.words().to_owned(),
            description: lines.join("\n"),
            ..ToolTip::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut label = format!(
            "{} — decided by {}",
            self.words(),
            decided_words(self.detection.decided_by)
        );
        if self.detection.conflict {
            label.push_str(" (conflict)");
        }
        vec![
            // TLT-SRS-064: a non-interactive status line comes first.
            StandardItem {
                label: escape_mnemonics(&label),
                enabled: false,
                ..StandardItem::default()
            }
            .into(),
            MenuItem::Separator,
            // TLT-SRS-065
            StandardItem {
                label: "_Re-detect".to_owned(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.sender.send(Event::Redetect);
                }),
                ..StandardItem::default()
            }
            .into(),
            StandardItem {
                label: "_Quit".to_owned(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.sender.send(Event::Quit);
                }),
                ..StandardItem::default()
            }
            .into(),
        ]
    }

    fn watcher_online(&self) {
        let _ = self.sender.send(Event::WatcherOnline);
    }

    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        let _ = self.sender.send(Event::WatcherOffline);
        // Keep running: the item re-registers when a host returns (TLT-SRS-066).
        true
    }
}

/// dbusmenu treats `_` as a mnemonic marker; double it to show it literally.
fn escape_mnemonics(label: &str) -> String {
    label.replace('_', "__")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_name_every_state() {
        for state in [
            SessionState::Wayland,
            SessionState::WaylandXwayland,
            SessionState::X11,
            SessionState::Unknown,
        ] {
            assert!(!state_words(state).is_empty());
        }
    }

    #[test]
    fn event_loop_times_out_only_with_a_deadline() {
        let (sender, receiver) = mpsc::channel();
        let deadline = Some(Instant::now() + Duration::from_millis(20));
        assert!(matches!(
            event_loop(&receiver, deadline, |_| Flow::Continue),
            LoopEnd::HostTimeout
        ));
        sender.send(Event::WatcherOnline).unwrap();
        sender.send(Event::Quit).unwrap();
        let mut seen = Vec::new();
        let end = event_loop(&receiver, deadline, |e| {
            seen.push(e);
            if e == Event::Quit {
                Flow::Stop
            } else {
                Flow::HostAppeared
            }
        });
        assert!(matches!(end, LoopEnd::Stopped));
        assert_eq!(seen, [Event::WatcherOnline, Event::Quit]);
    }

    // TLT-SRS-080: --icon-style beats the configuration, which beats colour.
    #[test]
    fn icon_style_precedence() {
        let profile = crate::profile::resolve_early(&[], &Env::default(), false);
        let config = Config {
            icon_style: Some("symbolic".to_owned()),
            ..Config::default()
        };
        assert_eq!(
            icon_style(Some(IconStyleArg::Mono), &config, &profile, "t"),
            IconStyle::Mono
        );
        assert_eq!(
            icon_style(None, &config, &profile, "t"),
            IconStyle::Symbolic
        );
        assert_eq!(
            icon_style(None, &Config::default(), &profile, "t"),
            IconStyle::Color
        );
        let unknown = Config {
            icon_style: Some("neon".to_owned()),
            ..Config::default()
        };
        assert_eq!(icon_style(None, &unknown, &profile, "t"), IconStyle::Color);
    }

    #[test]
    fn mnemonics_are_escaped() {
        assert_eq!(escape_mnemonics("wayland_xwayland"), "wayland__xwayland");
    }
}
