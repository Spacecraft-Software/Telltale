// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The X11 probes: socket presence, and the `XWAYLAND` extension query.

use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use x11rb::connection::RequestConnection;
use x11rb::rust_connection::{DefaultStream, RustConnection};

use crate::display::LocalDisplay;
use crate::error::ProbeError;

/// How long the X server has to complete the handshake and the query.
///
/// A local server answers in a few milliseconds. x11rb's blocking calls have
/// no timeout of their own, so the query runs on a helper thread and is
/// abandoned after this long; a wedged server then reads as unreachable.
const QUERY_TIMEOUT: Duration = Duration::from_millis(500);

/// Name of the extension Xwayland registers; X.Org never registers it.
const XWAYLAND_EXTENSION: &str = "XWAYLAND";

/// Returns `true` when the listening socket of `display` exists and is a
/// socket. Never connects to it.
pub(crate) fn socket_present(display: LocalDisplay) -> bool {
    std::fs::symlink_metadata(display.socket_path()).is_ok_and(|m| m.file_type().is_socket())
}

/// Connects to the local X server for `display` and asks whether it
/// advertises the `XWAYLAND` extension.
///
/// Only the filesystem socket is used, so the probe can never open a TCP
/// connection (TLT-SRS-074). The connection is closed before returning
/// (TLT-SRS-073), except when the server fails to answer within
/// [`QUERY_TIMEOUT`]: the helper thread then still owns it and closes it once
/// the server answers or the process exits.
pub(crate) fn query_xwayland(display: LocalDisplay) -> Result<bool, ProbeError> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("telltale-x11-probe".to_owned())
        .spawn(move || {
            // The receiver may be gone after a timeout; nothing to report then.
            let _ = sender.send(query_blocking(display));
        })
        .map_err(|e| ProbeError::io("x11 probe thread", e))?;
    receiver
        .recv_timeout(QUERY_TIMEOUT)
        .unwrap_or_else(|_| Err(ProbeError::timeout("x11 server")))
}

fn query_blocking(display: LocalDisplay) -> Result<bool, ProbeError> {
    let socket =
        UnixStream::connect(display.socket_path()).map_err(|e| ProbeError::io("x11 socket", e))?;
    let (stream, (family, address)) =
        DefaultStream::from_unix_stream(socket).map_err(|e| ProbeError::io("x11 socket", e))?;
    let (auth_name, auth_data) =
        x11rb_protocol::xauth::get_auth(family, &address, display.number())
            .map_err(|e| ProbeError::io("x11 authority file", e))?
            .unwrap_or_default();
    // Screen 0 always exists; the extension list is per server, not per screen.
    let connection =
        RustConnection::connect_to_stream_with_auth_info(stream, 0, auth_name, auth_data)
            .map_err(|e| ProbeError::upstream("x11 handshake", e))?;
    let present = connection
        .extension_information(XWAYLAND_EXTENSION)
        .map_err(|e| ProbeError::upstream("x11 extension query", e))?
        .is_some();
    drop(connection);
    Ok(present)
}
