// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! System-call traces of `telltale session get` (TLT-SRS-026, TLT-SRS-035,
//! TLT-SRS-074). Needs `strace`; CI installs it. Where it is missing the
//! tests print a notice and pass, so local runs stay green; CI is the gate.
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failed unwrap is a failed test"
)]

use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use serde_json::Value;

/// Skips, or fails when CI sets `TELLTALE_REQUIRE_TOOLS`.
fn skip(what: &str) {
    assert!(
        std::env::var_os("TELLTALE_REQUIRE_TOOLS").is_none(),
        "{what} (TELLTALE_REQUIRE_TOOLS is set)"
    );
    eprintln!("[INFO] {what}; skipping");
}

fn strace() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("STRACE") {
        return Some(PathBuf::from(path));
    }
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join("strace"))
        .find(|p| p.is_file())
}

/// A fake compositor: answers one `wl_display.sync` with `wl_callback.done`.
fn fake_compositor(path: &Path) -> thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).unwrap();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0_u8; 12];
            if stream.read_exact(&mut request).is_ok() {
                let mut reply = Vec::new();
                reply.extend_from_slice(&2_u32.to_ne_bytes()); // wl_callback@2
                reply.extend_from_slice(&(12_u32 << 16).to_ne_bytes()); // done, 12 bytes
                reply.extend_from_slice(&1_u32.to_ne_bytes()); // serial
                let _ = stream.write_all(&reply);
            }
        }
    })
}

/// Runs the binary under `strace` and returns (stdout JSON, trace text).
fn traced(strace: &Path, envs: &[(&str, &str)]) -> (Value, String) {
    let dir = tempfile::tempdir().unwrap();
    let trace = dir.path().join("trace");
    let output = Command::new(strace)
        .args(["-f", "-e", "trace=socket,connect", "-o"])
        .arg(&trace)
        .arg(env!("CARGO_BIN_EXE_telltale"))
        .args(["session", "get", "--json"])
        .env_clear()
        .envs(envs.iter().copied())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        serde_json::from_slice(&output.stdout).unwrap(),
        std::fs::read_to_string(trace).unwrap(),
    )
}

fn assert_no_network(trace: &str) {
    for family in ["AF_INET,", "AF_INET6,", "AF_INET ", "AF_INET6 "] {
        assert!(!trace.contains(family), "network socket opened:\n{trace}");
    }
}

// TLT-SRS-026, TLT-SRS-074: with a live Wayland socket, the X server is never
// contacted, even though an X socket exists.
#[test]
fn reachable_wayland_never_touches_the_x_socket() {
    let Some(strace) = strace() else {
        skip("strace not found");
        return;
    };
    let runtime = tempfile::tempdir().unwrap();
    let compositor = fake_compositor(&runtime.path().join("wayland-test"));

    // A fake X socket at a display number nothing else uses.
    let x_dir = Path::new("/tmp/.X11-unix");
    let display = 4917_u16;
    let x_socket = x_dir.join(format!("X{display}"));
    let _ = std::fs::remove_file(&x_socket);
    let Ok(_x_listener) = UnixListener::bind(&x_socket) else {
        skip(&format!("cannot create {}", x_socket.display()));
        return;
    };

    let display_var = format!(":{display}");
    let (doc, trace) = traced(
        &strace,
        &[
            ("WAYLAND_DISPLAY", "wayland-test"),
            ("XDG_RUNTIME_DIR", runtime.path().to_str().unwrap()),
            ("DISPLAY", &display_var),
        ],
    );
    let _ = std::fs::remove_file(&x_socket);
    compositor.join().unwrap();

    assert_eq!(doc["data"]["state"], "wayland_xwayland", "{doc}");
    assert!(trace.contains("wayland-test"), "{trace}");
    assert!(
        !trace.contains(&format!("X11-unix/X{display}")),
        "X socket contacted:\n{trace}"
    );
    assert_no_network(&trace);
}

// TLT-SRS-035, TLT-SRS-074: a remote DISPLAY is never contacted.
#[test]
fn remote_display_opens_no_network_socket() {
    let Some(strace) = strace() else {
        skip("strace not found");
        return;
    };
    for display in ["localhost:10.0", "host:0", "[::1]:0"] {
        let (doc, trace) = traced(&strace, &[("DISPLAY", display)]);
        assert_eq!(doc["data"]["state"], "unknown");
        assert_no_network(&trace);
    }
}
