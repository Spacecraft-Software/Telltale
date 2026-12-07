// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale tray run` against a private `dbus-daemon` and a mock
//! StatusNotifierWatcher. Each test starts its own bus, so tests run in
//! parallel without touching the desktop. Where `dbus-daemon` is missing
//! the tests print a notice and pass; CI has it.
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed unwrap is a failed test"
)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use zbus::blocking::Connection;

const BUS_NAME: &str = "org.spacecraftsoftware.Telltale";

/// The SNI `ToolTip` property: icon name, pixmaps, title, description.
type ToolTipValue = (String, Vec<(i32, i32, Vec<u8>)>, String, String);

/// A private session bus, killed on drop.
struct Bus {
    daemon: Child,
    address: String,
    _dir: tempfile::TempDir,
}

/// A minimal session-bus configuration, so the test does not depend on
/// where the system keeps its own.
const BUS_CONFIG: &str = r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=DIR</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#;

impl Bus {
    fn start() -> Option<Self> {
        let dir = tempfile::tempdir().ok()?;
        let config = dir.path().join("bus.conf");
        std::fs::write(&config, BUS_CONFIG.replace("DIR", dir.path().to_str()?)).ok()?;
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut line = String::new();
        BufReader::new(daemon.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        let address = line.trim().to_owned();
        if address.is_empty() {
            let _ = daemon.kill();
            return None;
        }
        Some(Self {
            daemon,
            address,
            _dir: dir,
        })
    }

    fn connect(&self) -> Connection {
        zbus::blocking::connection::Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

macro_rules! bus_or_skip {
    () => {
        match Bus::start() {
            Some(bus) => bus,
            None => {
                assert!(
                    std::env::var_os("TELLTALE_REQUIRE_TOOLS").is_none(),
                    "dbus-daemon is required (TELLTALE_REQUIRE_TOOLS is set)"
                );
                eprintln!("[INFO] dbus-daemon not available; skipping");
                return;
            }
        }
    };
}

/// A minimal `org.kde.StatusNotifierWatcher`.
#[derive(Clone, Default)]
struct Watcher {
    items: Arc<Mutex<Vec<String>>>,
    hosts: Arc<Mutex<Vec<String>>>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: &str) {
        self.items.lock().unwrap().push(service.to_owned());
    }

    fn register_status_notifier_host(&self, service: &str) {
        self.hosts.lock().unwrap().push(service.to_owned());
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        // The test itself plays the host.
        self.hosts.lock().is_ok()
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        i32::from(self.items.lock().is_err())
    }
}

/// Starts a watcher on `bus`; it stops when the returned connection drops.
fn start_watcher(bus: &Bus) -> (Connection, Watcher) {
    let watcher = Watcher::default();
    let connection = zbus::blocking::connection::Builder::address(bus.address.as_str())
        .unwrap()
        .name("org.kde.StatusNotifierWatcher")
        .unwrap()
        .serve_at("/StatusNotifierWatcher", watcher.clone())
        .unwrap()
        .build()
        .unwrap();
    (connection, watcher)
}

fn spawn_tray(bus: &Bus, extra_env: &[(&str, &str)], args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_telltale"))
        .args(["tray", "run", "--json"])
        .args(args)
        .env_clear()
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .envs(extra_env.iter().copied())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn wait_until(limit: Duration, mut condition: impl FnMut() -> bool) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if condition() {
            return Some(start.elapsed());
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}

fn wait_exit(child: &mut Child, limit: Duration) -> Option<(i32, Duration)> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return Some((status.code().unwrap_or(-1), start.elapsed()));
        }
        thread::sleep(Duration::from_millis(2));
    }
    None
}

fn stderr_lines(child: &mut Child) -> Vec<Value> {
    let mut text = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn signal(child: &Child, sig: &str) {
    Command::new("kill")
        .args([sig, &child.id().to_string()])
        .status()
        .unwrap();
}

fn item_property(bus: &Bus, service: &str, name: &str) -> zbus::zvariant::OwnedValue {
    let connection = bus.connect();
    let proxy = zbus::blocking::Proxy::new(
        &connection,
        service.to_owned(),
        "/StatusNotifierItem",
        "org.kde.StatusNotifierItem",
    )
    .unwrap();
    proxy.get_property(name).unwrap()
}

fn property_string(bus: &Bus, service: &str, name: &str) -> String {
    String::try_from(item_property(bus, service, name)).unwrap()
}

// TLT-SRS-045 (code 6)
#[test]
fn no_session_bus_exits_6() {
    let output = Command::new(env!("CARGO_BIN_EXE_telltale"))
        .args(["tray", "run", "--json"])
        .env_clear()
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/telltale-test-bus",
        )
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(6));
    let line = String::from_utf8(output.stderr).unwrap();
    let error: Value = serde_json::from_str(line.lines().last().unwrap()).unwrap();
    assert_eq!(error["error"]["code"], "BUS_UNAVAILABLE");
}

// TLT-SRS-045 (code 7), TLT-SRS-067: one warning, then the timeout.
#[test]
fn no_tray_host_warns_once_then_times_out_with_7() {
    let bus = bus_or_skip!();
    let mut tray = spawn_tray(&bus, &[], &["--host-timeout", "1"]);
    let (code, _) = wait_exit(&mut tray, Duration::from_secs(5)).unwrap();
    assert_eq!(code, 7);
    let lines = stderr_lines(&mut tray);
    let warnings = lines
        .iter()
        .filter(|l| l["diagnostic"]["code"] == "NO_TRAY_HOST")
        .count();
    assert_eq!(warnings, 1);
    assert_eq!(lines.last().unwrap()["error"]["code"], "NO_TRAY_HOST");
}

// TLT-SRS-060, TLT-SRS-062, TLT-SRS-063, TLT-SRS-069, TLT-SRS-082
#[test]
fn registers_and_describes_the_state_in_words() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    // XDG_SESSION_TYPE claims x11 while nothing is reachable: a conflict.
    let mut tray = spawn_tray(&bus, &[("XDG_SESSION_TYPE", "x11")], &[]);
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .expect("item registered");
    let service = watcher.items.lock().unwrap()[0].clone();

    assert_eq!(
        property_string(&bus, &service, "Title"),
        "Telltale: Unknown session"
    );
    assert_eq!(
        property_string(&bus, &service, "IconAccessibleDesc"),
        "Session: Unknown session"
    );
    let (_icon, _pixmaps, title, description): ToolTipValue =
        item_property(&bus, &service, "ToolTip").try_into().unwrap();
    assert_eq!(title, "Unknown session");
    assert!(
        description.contains("Conflict: xdg_session_type reports x11"),
        "{description}"
    );

    signal(&tray, "-TERM");
    let (code, elapsed) = wait_exit(&mut tray, Duration::from_secs(2)).unwrap();
    assert_eq!(code, 0);
    assert!(elapsed <= Duration::from_millis(500), "{elapsed:?}");
}

// TLT-SRS-069 (SIGINT)
#[test]
fn sigint_exits_0_quickly() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let mut tray = spawn_tray(&bus, &[], &[]);
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();
    signal(&tray, "-INT");
    let (code, elapsed) = wait_exit(&mut tray, Duration::from_secs(2)).unwrap();
    assert_eq!(code, 0);
    assert!(elapsed <= Duration::from_millis(500), "{elapsed:?}");
}

// TLT-SRS-066, TLT-SRS-067: a late host, then a restarted host.
#[test]
fn registers_with_a_late_host_and_after_a_host_restart() {
    let bus = bus_or_skip!();
    let mut tray = spawn_tray(&bus, &[], &[]);
    // Let the tray start with no host at all.
    wait_until(Duration::from_secs(5), || {
        let c = bus.connect();
        zbus::blocking::fdo::DBusProxy::new(&c)
            .ok()
            .and_then(|d| d.name_has_owner(BUS_NAME.try_into().unwrap()).ok())
            .unwrap_or(false)
    })
    .unwrap();

    let (first_connection, first) = start_watcher(&bus);
    wait_until(Duration::from_secs(1), || {
        !first.items.lock().unwrap().is_empty()
    })
    .expect("registered with a late host");

    drop(first_connection);
    let (_second_connection, second) = start_watcher(&bus);
    let took = wait_until(Duration::from_secs(1), || {
        !second.items.lock().unwrap().is_empty()
    });
    assert!(took.is_some(), "re-registered within 1 s");

    signal(&tray, "-TERM");
    assert_eq!(wait_exit(&mut tray, Duration::from_secs(2)).unwrap().0, 0);
}

// TLT-SRS-070
#[test]
fn second_instance_exits_5() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let mut first = spawn_tray(&bus, &[], &[]);
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();
    let mut second = spawn_tray(&bus, &[], &[]);
    let (code, _) = wait_exit(&mut second, Duration::from_secs(5)).unwrap();
    assert_eq!(code, 5);
    let error = stderr_lines(&mut second).pop().unwrap();
    assert_eq!(error["error"]["code"], "CONFLICT");
    assert!(error["error"]["hint"].as_str().unwrap().contains(BUS_NAME));
    signal(&first, "-TERM");
    assert_eq!(wait_exit(&mut first, Duration::from_secs(2)).unwrap().0, 0);
}

// TLT-SRS-083: a native frontend replaces the tray, which exits 0.
#[test]
fn native_frontend_takes_over_the_name() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let mut tray = spawn_tray(&bus, &[], &[]);
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();

    let frontend = bus.connect();
    let reply = zbus::blocking::fdo::DBusProxy::new(&frontend)
        .unwrap()
        .request_name(
            BUS_NAME.try_into().unwrap(),
            zbus::fdo::RequestNameFlags::ReplaceExisting.into(),
        )
        .unwrap();
    assert_eq!(reply, zbus::fdo::RequestNameReply::PrimaryOwner);
    let (code, elapsed) = wait_exit(&mut tray, Duration::from_secs(2)).unwrap();
    assert_eq!(code, 0);
    assert!(elapsed <= Duration::from_secs(1), "{elapsed:?}");
}

/// A fake compositor that answers every `wl_display.sync`.
fn fake_compositor(path: &Path) {
    let listener = UnixListener::bind(path).unwrap();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0_u8; 12];
            if stream.read_exact(&mut request).is_ok() {
                let mut reply = Vec::new();
                reply.extend_from_slice(&2_u32.to_ne_bytes());
                reply.extend_from_slice(&(12_u32 << 16).to_ne_bytes());
                reply.extend_from_slice(&1_u32.to_ne_bytes());
                let _ = stream.write_all(&reply);
            }
        }
    });
}

// TLT-SRS-068: SIGHUP re-classifies and updates the item within 100 ms.
#[test]
fn sighup_redetects_within_100_ms() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let runtime = tempfile::tempdir().unwrap();
    let runtime_path = runtime.path().to_str().unwrap().to_owned();
    let mut tray = spawn_tray(
        &bus,
        &[
            ("WAYLAND_DISPLAY", "wayland-test"),
            ("XDG_RUNTIME_DIR", &runtime_path),
        ],
        &[],
    );
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();
    let service = watcher.items.lock().unwrap()[0].clone();
    assert_eq!(
        property_string(&bus, &service, "Title"),
        "Telltale: Unknown session"
    );

    // A compositor appears; SIGHUP must pick it up. One connection and proxy,
    // made before the signal, so the measured time is the daemon's and not
    // the test's connection set-up (which, under a loaded parallel test run,
    // alone could approach the budget).
    fake_compositor(&runtime.path().join("wayland-test"));
    let connection = bus.connect();
    // No property cache: SNI announces changes with NewTitle, not with
    // PropertiesChanged, so a cached Title would never refresh.
    let item = zbus::blocking::proxy::Builder::<zbus::blocking::Proxy<'_>>::new(&connection)
        .destination(service.clone())
        .unwrap()
        .path("/StatusNotifierItem")
        .unwrap()
        .interface("org.kde.StatusNotifierItem")
        .unwrap()
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .unwrap();
    signal(&tray, "-HUP");
    let took = wait_until(Duration::from_secs(2), || {
        item.get_property::<String>("Title")
            .is_ok_and(|t| t == "Telltale: Wayland")
    });
    let took = took.expect("title updated after SIGHUP");
    assert!(took <= Duration::from_millis(100), "{took:?}");

    signal(&tray, "-TERM");
    assert_eq!(wait_exit(&mut tray, Duration::from_secs(2)).unwrap().0, 0);
}

/// A fake compositor that answers every sync and counts connections the
/// client opened and later closed.
fn counting_compositor(path: &Path) -> (Arc<Mutex<u32>>, Arc<Mutex<u32>>) {
    let listener = UnixListener::bind(path).unwrap();
    let (opened, closed) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0)));
    let (o, c) = (Arc::clone(&opened), Arc::clone(&closed));
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            *o.lock().unwrap() += 1;
            let c = Arc::clone(&c);
            thread::spawn(move || {
                let mut request = [0_u8; 12];
                if stream.read_exact(&mut request).is_ok() {
                    let mut reply = Vec::new();
                    reply.extend_from_slice(&2_u32.to_ne_bytes());
                    reply.extend_from_slice(&(12_u32 << 16).to_ne_bytes());
                    reply.extend_from_slice(&1_u32.to_ne_bytes());
                    let _ = stream.write_all(&reply);
                }
                // Reading 0 bytes means the client closed its end.
                let mut rest = Vec::new();
                let _ = stream.read_to_end(&mut rest);
                *c.lock().unwrap() += 1;
            });
        }
    });
    (opened, closed)
}

// TLT-SRS-073: the running daemon holds no display-server connection.
#[test]
fn display_connection_is_closed_after_classification() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let runtime = tempfile::tempdir().unwrap();
    let (opened, closed) = counting_compositor(&runtime.path().join("wayland-test"));
    let runtime_path = runtime.path().to_str().unwrap().to_owned();
    let mut tray = spawn_tray(
        &bus,
        &[
            ("WAYLAND_DISPLAY", "wayland-test"),
            ("XDG_RUNTIME_DIR", &runtime_path),
        ],
        &[],
    );
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();
    let service = watcher.items.lock().unwrap()[0].clone();
    assert_eq!(
        property_string(&bus, &service, "Title"),
        "Telltale: Wayland"
    );
    let settled = wait_until(Duration::from_secs(2), || {
        let (o, c) = (*opened.lock().unwrap(), *closed.lock().unwrap());
        o >= 1 && o == c
    });
    assert!(
        settled.is_some(),
        "connections still open while the tray runs"
    );
    assert!(
        tray.try_wait().unwrap().is_none(),
        "the tray is still running"
    );
    signal(&tray, "-TERM");
    assert_eq!(wait_exit(&mut tray, Duration::from_secs(2)).unwrap().0, 0);
}

fn strace() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("STRACE") {
        return Some(path.into());
    }
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join("strace"))
        .find(|p| p.is_file())
}

// TLT-SRS-074, TLT-SRS-075: the tray opens only AF_UNIX sockets and never
// creates or writes a file.
#[test]
fn tray_uses_only_local_sockets_and_writes_no_file() {
    let Some(strace) = strace() else {
        assert!(
            std::env::var_os("TELLTALE_REQUIRE_TOOLS").is_none(),
            "strace is required (TELLTALE_REQUIRE_TOOLS is set)"
        );
        eprintln!("[INFO] strace not found; skipping the TLT-SRS-074/075 trace");
        return;
    };
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let dir = tempfile::tempdir().unwrap();
    let trace = dir.path().join("trace");
    let mut tray = Command::new(strace)
        .args(["-f", "-e", "trace=socket,openat,open,creat,rename,renameat,renameat2,unlink,unlinkat,mkdir,mkdirat", "-o"])
        .arg(&trace)
        .arg(env!("CARGO_BIN_EXE_telltale"))
        .args(["tray", "run", "--json"])
        .env_clear()
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env("DISPLAY", "localhost:10.0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_until(Duration::from_secs(10), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .expect("registered under strace");
    // strace forwards the signal to the traced child.
    signal(&tray, "-TERM");
    let _ = wait_exit(&mut tray, Duration::from_secs(5));
    let text = std::fs::read_to_string(trace).unwrap();

    for family in ["AF_INET,", "AF_INET6,"] {
        assert!(!text.contains(family), "network socket opened:\n{text}");
    }
    let writes: Vec<&str> = text
        .lines()
        .filter(|l| {
            let opens_for_write = (l.contains("openat(") || l.contains("open("))
                && ["O_WRONLY", "O_RDWR", "O_CREAT", "O_TRUNC"]
                    .iter()
                    .any(|f| l.contains(f))
                && !l.contains("\"/dev/null\"");
            let changes_tree = ["creat(", "rename", "unlink", "mkdir"]
                .iter()
                .any(|c| l.contains(c))
                && !l.contains("= -1");
            opens_for_write || changes_tree
        })
        .collect();
    assert!(writes.is_empty(), "file writes:\n{}", writes.join("\n"));
}

/// Voluntary context switches of every thread of `pid`.
fn voluntary_switches(pid: u32) -> u64 {
    std::fs::read_dir(format!("/proc/{pid}/task"))
        .unwrap()
        .flatten()
        .filter_map(|task| std::fs::read_to_string(task.path().join("status")).ok())
        .filter_map(|status| {
            status
                .lines()
                .find_map(|l| l.strip_prefix("voluntary_ctxt_switches:"))
                .and_then(|v| v.trim().parse::<u64>().ok())
        })
        .sum()
}

// TLT-SRS-071 (regression guard): the idle daemon does not wake up. The
// 600 s budget is measured on the reference machine; this 10 s window
// catches any periodic timer, such as the `blocking` 1.7.0 pool thread
// that woke every 500 ms (smol-rs/blocking#83).
#[test]
fn idle_tray_does_not_wake_up() {
    let bus = bus_or_skip!();
    let (_watcher_connection, watcher) = start_watcher(&bus);
    let mut tray = spawn_tray(&bus, &[], &[]);
    wait_until(Duration::from_secs(5), || {
        !watcher.items.lock().unwrap().is_empty()
    })
    .unwrap();
    // Let start-up work (and any short-lived pool thread) finish.
    thread::sleep(Duration::from_secs(2));
    let before = voluntary_switches(tray.id());
    thread::sleep(Duration::from_secs(10));
    let woke = voluntary_switches(tray.id()).saturating_sub(before);
    signal(&tray, "-TERM");
    let _ = wait_exit(&mut tray, Duration::from_secs(2));
    assert!(
        woke <= 1,
        "{woke} voluntary context switches in 10 s of idling"
    );
}
