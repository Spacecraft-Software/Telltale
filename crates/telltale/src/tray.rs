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
    /// The tray host's well-known name gained an owner (our own watch).
    HostAppeared,
    /// The tray host's well-known name lost its owner (our own watch).
    HostGone,
}

/// How long `ksni` gets to confirm a newly appeared tray host before the
/// SNI service is restarted. It normally confirms within milliseconds.
const HOST_CONFIRM_GRACE: Duration = Duration::from_millis(300);

/// Tracks whether the tray host is present and whether `ksni` registered
/// with it, and decides when to restart the SNI service.
///
/// `ksni` 0.3.8 tries to register first and subscribes to the host's
/// `NameOwnerChanged` only afterwards, so a host that appears in between is
/// never noticed and the icon never shows (TLT-SRS-067). Telltale watches the
/// host itself, subscribed before `ksni` starts; when the host is present but
/// `ksni` still reports it offline after [`HOST_CONFIRM_GRACE`], the service
/// is restarted, which registers at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HostTracker {
    host_present: bool,
    ksni_online: bool,
    confirm_by: Option<Instant>,
}

impl HostTracker {
    const fn new(host_present: bool) -> Self {
        // ksni reports nothing when its first registration succeeds.
        Self {
            host_present,
            ksni_online: true,
            confirm_by: None,
        }
    }

    fn host_appeared(&mut self, now: Instant) {
        self.host_present = true;
        if !self.ksni_online {
            self.confirm_by = Some(now + HOST_CONFIRM_GRACE);
        }
    }

    fn host_gone(&mut self) {
        self.host_present = false;
        self.confirm_by = None;
    }

    fn ksni_online(&mut self) {
        self.ksni_online = true;
        self.confirm_by = None;
    }

    fn ksni_offline(&mut self, now: Instant) {
        self.ksni_online = false;
        // The host may already be back: ksni's report can trail our watch.
        if self.host_present {
            self.confirm_by = Some(now + HOST_CONFIRM_GRACE);
        }
    }

    /// `true` when ksni missed a present host and must be restarted.
    fn restart_due(&self, now: Instant) -> bool {
        self.host_present && !self.ksni_online && self.confirm_by.is_some_and(|at| at <= now)
    }

    fn restarted(&mut self) {
        self.ksni_online = true;
        self.confirm_by = None;
    }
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

    // Subscribe to the host's appearances before asking whether it is
    // there and before ksni starts, so no appearance can slip between.
    watch_host(&bus, sender.clone(), command)?;
    let host_present = has_owner(&bus, WATCHER);
    let mut host_deadline = initial_host_deadline(host_present, options, profile, command);

    let spawn = |detection: Detection| spawn_indicator(detection, &theme, style, &sender, command);
    let mut detection = detect(&SystemProbes::new());
    let mut handle = spawn(detection.clone())?;
    let mut tracker = HostTracker::new(host_present);

    let outcome = loop {
        let deadline = [host_deadline, tracker.confirm_by]
            .into_iter()
            .flatten()
            .min();
        let event = match next_event(&receiver, deadline) {
            Next::Event(event) => event,
            Next::Closed => break LoopEnd::Stopped,
            Next::Timeout => {
                let now = Instant::now();
                if host_deadline.is_some_and(|at| at <= now) {
                    break LoopEnd::HostTimeout;
                }
                if tracker.restart_due(now) {
                    Diagnostic::new(
                        Severity::Info,
                        "TRAY_REREGISTER",
                        "the tray host appeared unnoticed; restarting the tray item",
                        command,
                    )
                    .emit(profile);
                    handle.shutdown().wait();
                    handle = spawn(detection.clone())?;
                    tracker.restarted();
                }
                continue;
            }
        };
        let now = Instant::now();
        match event {
            Event::Redetect | Event::Signal(SIGHUP) => {
                detection = detect(&SystemProbes::new());
                let update = detection.clone();
                handle.update(|t| t.set_detection(update));
            }
            Event::HostAppeared => {
                host_deadline = None;
                tracker.host_appeared(now);
            }
            Event::HostGone => tracker.host_gone(),
            Event::WatcherOnline => {
                host_deadline = None;
                tracker.ksni_online();
            }
            Event::WatcherOffline => {
                tracker.ksni_offline(now);
                Diagnostic::new(
                    Severity::Warn,
                    "TRAY_HOST_LOST",
                    "the tray host went away; waiting for it to return",
                    command,
                )
                .emit(profile);
            }
            Event::Quit | Event::Signal(_) | Event::NameLost => break LoopEnd::Stopped,
        }
    };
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

enum LoopEnd {
    Stopped,
    HostTimeout,
}

/// Warns once when no tray host is present, and returns the
/// `--host-timeout` deadline that then applies (TLT-SRS-067).
fn initial_host_deadline(
    host_present: bool,
    options: &Options,
    profile: &Profile,
    command: &str,
) -> Option<Instant> {
    if host_present {
        return None;
    }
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
}

/// Starts the SNI service for `detection`.
fn spawn_indicator(
    detection: Detection,
    theme: &Resolved,
    style: IconStyle,
    sender: &Sender<Event>,
    command: &str,
) -> Result<ksni::blocking::Handle<Indicator>, AppError> {
    Indicator::new(detection, theme, style, sender.clone())
        .assume_sni_available(true)
        .spawn()
        .map_err(|e| {
            AppError::new(
                "BUS_UNAVAILABLE",
                BUS_UNAVAILABLE,
                format!("tray service: {e}"),
                "telltale describe --json",
                command,
            )
        })
}

enum Next {
    Event(Event),
    Timeout,
    Closed,
}

/// Waits for the next event, or until `deadline`. Without a deadline it
/// waits indefinitely, so the idle daemon never wakes on its own.
fn next_event(receiver: &Receiver<Event>, deadline: Option<Instant>) -> Next {
    match deadline {
        Some(at) => match receiver.recv_timeout(at.saturating_duration_since(Instant::now())) {
            Ok(event) => Next::Event(event),
            Err(RecvTimeoutError::Timeout) => Next::Timeout,
            Err(RecvTimeoutError::Disconnected) => Next::Closed,
        },
        None => receiver.recv().map_or(Next::Closed, Next::Event),
    }
}

/// Forwards the tray host's appearances and disappearances. The match rule
/// is installed before this returns, so the caller can then check presence
/// without a gap.
fn watch_host(
    bus: &zbus::blocking::Connection,
    sender: Sender<Event>,
    command: &str,
) -> Result<(), AppError> {
    let bus_error = |e: zbus::Error| {
        AppError::new(
            "BUS_UNAVAILABLE",
            BUS_UNAVAILABLE,
            format!("watch the tray host: {e}"),
            "telltale describe --json",
            command,
        )
    };
    let dbus = zbus::blocking::fdo::DBusProxy::new(bus).map_err(bus_error)?;
    let changes = dbus
        .receive_name_owner_changed_with_args(&[(0, WATCHER)])
        .map_err(bus_error)?;
    let _ = thread::Builder::new()
        .name("telltale-host".to_owned())
        .spawn(move || {
            for change in changes {
                let Ok(args) = change.args() else { continue };
                let event = if args.new_owner().is_some() {
                    Event::HostAppeared
                } else {
                    Event::HostGone
                };
                if sender.send(event).is_err() {
                    return;
                }
            }
        });
    Ok(())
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
    fn next_event_times_out_only_with_a_deadline() {
        let (sender, receiver) = mpsc::channel();
        let deadline = Some(Instant::now() + Duration::from_millis(20));
        assert!(matches!(next_event(&receiver, deadline), Next::Timeout));
        sender.send(Event::Quit).unwrap();
        assert!(matches!(
            next_event(&receiver, None),
            Next::Event(Event::Quit)
        ));
        drop(sender);
        assert!(matches!(next_event(&receiver, None), Next::Closed));
    }

    // TLT-SRS-066, TLT-SRS-067: the ksni start-up race and its neighbours.
    #[test]
    fn host_tracker_restarts_only_when_ksni_missed_a_present_host() {
        let t0 = Instant::now();
        let late = t0 + HOST_CONFIRM_GRACE;

        // Host present from the start: ksni registered, nothing to do.
        let tracker = HostTracker::new(true);
        assert!(!tracker.restart_due(late));

        // The race: ksni fails to register (offline), then the host appears
        // and ksni, not yet subscribed, never reports it online.
        let mut tracker = HostTracker::new(false);
        tracker.ksni_offline(t0);
        tracker.host_appeared(t0);
        assert!(!tracker.restart_due(t0), "not before the grace period");
        assert!(tracker.restart_due(late));
        tracker.restarted();
        assert!(!tracker.restart_due(late));

        // Same race, with ksni's offline report trailing our host watch.
        let mut tracker = HostTracker::new(false);
        tracker.host_appeared(t0);
        tracker.ksni_offline(t0);
        assert!(tracker.restart_due(late));

        // Normal late host: ksni notices it and reports online.
        let mut tracker = HostTracker::new(false);
        tracker.ksni_offline(t0);
        tracker.host_appeared(t0);
        tracker.ksni_online();
        assert!(!tracker.restart_due(late));

        // Host restart: offline, gone, back, online. No restart.
        let mut tracker = HostTracker::new(true);
        tracker.ksni_offline(t0);
        tracker.host_gone();
        assert!(!tracker.restart_due(late), "host away: wait for it");
        tracker.host_appeared(t0);
        tracker.ksni_online();
        assert!(!tracker.restart_due(late));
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
