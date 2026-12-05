// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `telltale bar watch` end to end: line formats, event-driven output and
//! a reader that goes away (M4).
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed unwrap is a failed test"
)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

fn spawn(style: &str, envs: &[(&str, &str)]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_telltale"))
        .args(["bar", "watch", "--style", style])
        .env_clear()
        .envs(envs.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Forwards stdout lines to a channel so tests can wait with a timeout.
fn lines(stdout: ChildStdout) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { return };
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    receiver
}

fn signal(child: &Child, sig: &str) {
    Command::new("kill")
        .args([sig, &child.id().to_string()])
        .status()
        .unwrap();
}

fn wait_exit(child: &mut Child, limit: Duration) -> Option<i32> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}

fn first_line(style: &str, envs: &[(&str, &str)]) -> String {
    let mut child = spawn(style, envs);
    let receiver = lines(child.stdout.take().unwrap());
    let line = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    signal(&child, "-TERM");
    assert_eq!(wait_exit(&mut child, Duration::from_secs(2)), Some(0));
    line
}

// TLT-SRS-090
#[test]
fn waybar_line_is_one_json_object_with_four_fields() {
    let line = first_line("waybar", &[]);
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["text"], "Unknown");
    assert_eq!(value["alt"], "unknown");
    // logind, when the host has one, may report a session type and so add
    // the conflict class; the state class is always first.
    let class = &value["class"];
    assert!(class == "unknown" || class[0] == "unknown", "{class}");
    assert!(
        value["tooltip"]
            .as_str()
            .unwrap()
            .starts_with("Unknown session")
    );
}

#[test]
fn waybar_class_marks_a_conflict() {
    let line = first_line("waybar", &[("XDG_SESSION_TYPE", "wayland")]);
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["class"], serde_json::json!(["unknown", "conflict"]));
}

// TLT-SRS-091, TLT-SRS-094
#[test]
fn polybar_line_is_coloured_unless_no_color() {
    let line = first_line("polybar", &[]);
    assert!(
        line.starts_with("%{F#") && line.ends_with("Unknown%{F-}"),
        "{line}"
    );
    assert_eq!(first_line("polybar", &[("NO_COLOR", "1")]), "Unknown");
}

// TLT-SRS-092
#[test]
fn plain_line_is_the_slug() {
    assert_eq!(first_line("plain", &[]), "unknown");
}

/// A fake compositor answering every `wl_display.sync`.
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

// TLT-SRS-093: a line at start-up and after each re-classification, never
// otherwise.
#[test]
fn prints_only_at_start_up_and_after_sighup() {
    let runtime = tempfile::tempdir().unwrap();
    let runtime_path = runtime.path().to_str().unwrap().to_owned();
    let mut child = spawn(
        "plain",
        &[
            ("WAYLAND_DISPLAY", "wayland-test"),
            ("XDG_RUNTIME_DIR", &runtime_path),
        ],
    );
    let receiver = lines(child.stdout.take().unwrap());
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(5)).unwrap(),
        "unknown"
    );
    assert!(
        receiver.recv_timeout(Duration::from_millis(1500)).is_err(),
        "no line while idle"
    );

    fake_compositor(&runtime.path().join("wayland-test"));
    signal(&child, "-HUP");
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
        "wayland"
    );
    assert!(
        receiver.recv_timeout(Duration::from_millis(500)).is_err(),
        "exactly one line per SIGHUP"
    );

    signal(&child, "-TERM");
    assert_eq!(wait_exit(&mut child, Duration::from_secs(2)), Some(0));
}

// TLT-SRS-095: the bar closes the pipe; the next write ends the process
// with code 0 and no panic.
#[test]
fn closed_reader_exits_0() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_telltale"))
        .args(["bar", "watch", "--style", "plain"])
        .env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    drop(stdout);
    signal(&child, "-HUP");
    assert_eq!(wait_exit(&mut child, Duration::from_secs(2)), Some(0));
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(!stderr.contains("panicked"), "{stderr}");
}

#[test]
fn missing_style_names_the_flag() {
    let output = Command::new(env!("CARGO_BIN_EXE_telltale"))
        .args(["bar", "watch", "--json"])
        .env_clear()
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--style"),
        "{error}"
    );
    assert_eq!(error["error"]["hint"], "telltale bar watch --help");
}
