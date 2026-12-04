// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Wayland probe: one `wl_display.sync` round trip over the socket.
//!
//! A full Wayland client library is not needed to ask "does a compositor
//! answer here?". The probe sends one `wl_display.sync` request and waits for
//! the matching `wl_callback.done` event. That proves a live compositor, not
//! merely a stale socket file, at the cost of a few dozen lines.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::ProbeError;

/// How long the compositor has to answer the round trip.
///
/// A live compositor answers in well under a millisecond. The ceiling keeps
/// `session get` inside its 25 ms budget's order of magnitude even when a
/// compositor is wedged; raising it delays every detection on a hung session.
const ROUND_TRIP_TIMEOUT: Duration = Duration::from_millis(250);

/// Upper bound on bytes read while waiting for `wl_callback.done`.
///
/// The compositor sends `wl_callback.done` and `wl_display.delete_id`, 24
/// bytes in all. The bound stops a misbehaving peer from keeping the probe
/// reading forever.
const MAX_READ_BYTES: usize = 4096;

/// Wayland object id of the `wl_display` singleton (fixed by the protocol).
const DISPLAY_ID: u32 = 1;
/// Object id the probe allocates for its `wl_callback`; the first client id.
const CALLBACK_ID: u32 = 2;
/// `wl_display.sync` request opcode, and also the `wl_display.error` and
/// `wl_callback.done` event opcodes (all are opcode 0 in `wayland.xml`).
const OPCODE_ZERO: u16 = 0;
/// Size of a Wayland message header: object id, then size and opcode.
const HEADER_LEN: usize = 8;

/// Resolves the socket named by a `WAYLAND_DISPLAY` value.
///
/// An absolute value is used as is; a relative one is joined to
/// `XDG_RUNTIME_DIR`. Returns `None` when `WAYLAND_DISPLAY` is unset or
/// empty, or when it is relative and `XDG_RUNTIME_DIR` is unset. Unlike
/// libwayland, an unset `WAYLAND_DISPLAY` does **not** default to
/// `wayland-0`: PRD §5.2 row 3 relies on a stripped environment reaching the
/// X server probe.
pub(crate) fn socket_path(
    wayland_display: Option<&Path>,
    runtime_dir: Option<&Path>,
) -> Option<PathBuf> {
    let name = wayland_display.filter(|p| !p.as_os_str().is_empty())?;
    if name.is_absolute() {
        return Some(name.to_path_buf());
    }
    let runtime_dir = runtime_dir.filter(|p| !p.as_os_str().is_empty())?;
    Some(runtime_dir.join(name))
}

/// Connects to `path` and completes one `wl_display.sync` round trip.
pub(crate) fn probe(path: &Path) -> Result<(), ProbeError> {
    let stream = UnixStream::connect(path).map_err(|e| ProbeError::io("wayland socket", e))?;
    stream
        .set_read_timeout(Some(ROUND_TRIP_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(ROUND_TRIP_TIMEOUT)))
        .map_err(|e| ProbeError::io("wayland socket", e))?;
    round_trip(stream)
}

/// Sends `wl_display.sync` on `stream` and waits for `wl_callback.done`.
fn round_trip(mut stream: impl Read + Write) -> Result<(), ProbeError> {
    stream
        .write_all(&sync_request())
        .map_err(|e| map_io(e, "wayland sync request"))?;

    let mut buffer = Vec::with_capacity(64);
    let mut chunk = [0_u8; 256];
    loop {
        while let Some(event) = take_message(&mut buffer)? {
            match event {
                (CALLBACK_ID, OPCODE_ZERO) => return Ok(()),
                (DISPLAY_ID, OPCODE_ZERO) => {
                    return Err(ProbeError::protocol(
                        "wayland socket",
                        "compositor sent wl_display.error",
                    ));
                }
                _ => {}
            }
        }
        if buffer.len() >= MAX_READ_BYTES {
            return Err(ProbeError::protocol(
                "wayland socket",
                "no wl_callback.done",
            ));
        }
        let read = stream
            .read(&mut chunk)
            .map_err(|e| map_io(e, "wayland sync reply"))?;
        if read == 0 {
            return Err(ProbeError::protocol(
                "wayland socket",
                "compositor closed the connection",
            ));
        }
        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
}

/// Encodes `wl_display@1.sync(new_id wl_callback@2)` in native byte order.
fn sync_request() -> [u8; 12] {
    const SIZE: u32 = 12;
    let mut request = [0_u8; 12];
    request[0..4].copy_from_slice(&DISPLAY_ID.to_ne_bytes());
    request[4..8].copy_from_slice(&((SIZE << 16) | u32::from(OPCODE_ZERO)).to_ne_bytes());
    request[8..12].copy_from_slice(&CALLBACK_ID.to_ne_bytes());
    request
}

/// Removes one complete message from the front of `buffer`, returning its
/// object id and opcode, or `None` when the buffer holds no complete message.
fn take_message(buffer: &mut Vec<u8>) -> Result<Option<(u32, u16)>, ProbeError> {
    let Some(header) = buffer.get(..HEADER_LEN) else {
        return Ok(None);
    };
    let word = |range: std::ops::Range<usize>| {
        header
            .get(range)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map_or(0, u32::from_ne_bytes)
    };
    let object = word(0..4);
    let size_and_opcode = word(4..8);
    let size = usize::from(u16::try_from(size_and_opcode >> 16).unwrap_or(u16::MAX));
    let opcode = u16::try_from(size_and_opcode & 0xffff).unwrap_or(u16::MAX);
    if size < HEADER_LEN {
        return Err(ProbeError::protocol(
            "wayland socket",
            "malformed message header",
        ));
    }
    if buffer.len() < size {
        return Ok(None);
    }
    buffer.drain(..size);
    Ok(Some((object, opcode)))
}

/// Maps a read or write error, turning socket timeouts into
/// [`ProbeError::is_timeout`] errors.
fn map_io(error: std::io::Error, context: &'static str) -> ProbeError {
    match error.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
            ProbeError::timeout(context)
        }
        _ => ProbeError::io(context, error),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    /// A fake socket: records writes, serves canned reads.
    struct FakeSocket {
        written: Vec<u8>,
        reply: Cursor<Vec<u8>>,
    }

    impl FakeSocket {
        fn new(reply: Vec<u8>) -> Self {
            Self {
                written: Vec::new(),
                reply: Cursor::new(reply),
            }
        }
    }

    impl Read for FakeSocket {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.reply.read(buf)
        }
    }

    impl Write for FakeSocket {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn message(object: u32, opcode: u16, args: &[u32]) -> Vec<u8> {
        let size = u32::try_from(HEADER_LEN + 4 * args.len()).unwrap();
        let mut out = Vec::new();
        out.extend_from_slice(&object.to_ne_bytes());
        out.extend_from_slice(&((size << 16) | u32::from(opcode)).to_ne_bytes());
        for arg in args {
            out.extend_from_slice(&arg.to_ne_bytes());
        }
        out
    }

    #[test]
    fn sync_request_is_well_formed() {
        let mut socket = FakeSocket::new(message(CALLBACK_ID, 0, &[42]));
        round_trip(&mut socket).unwrap();
        assert_eq!(socket.written, message(DISPLAY_ID, 0, &[CALLBACK_ID]));
    }

    #[test]
    fn done_after_other_events_succeeds() {
        let mut reply = message(DISPLAY_ID, 1, &[3]); // wl_display.delete_id
        reply.extend(message(CALLBACK_ID, 0, &[7]));
        round_trip(FakeSocket::new(reply)).unwrap();
    }

    #[test]
    fn display_error_fails() {
        let error = round_trip(FakeSocket::new(message(DISPLAY_ID, 0, &[1, 2, 0]))).unwrap_err();
        assert!(error.is_protocol());
    }

    #[test]
    fn closed_connection_fails() {
        let error = round_trip(FakeSocket::new(Vec::new())).unwrap_err();
        assert!(error.is_protocol());
    }

    #[test]
    fn malformed_header_fails() {
        let mut bad = message(CALLBACK_ID, 0, &[]);
        bad[4..8].copy_from_slice(&(4_u32 << 16).to_ne_bytes());
        assert!(round_trip(FakeSocket::new(bad)).unwrap_err().is_protocol());
    }

    #[test]
    fn socket_path_resolution() {
        let run = Path::new("/run/user/1000");
        assert_eq!(
            socket_path(Some(Path::new("wayland-1")), Some(run)),
            Some(PathBuf::from("/run/user/1000/wayland-1"))
        );
        assert_eq!(
            socket_path(Some(Path::new("/tmp/w")), None),
            Some(PathBuf::from("/tmp/w"))
        );
        assert_eq!(socket_path(Some(Path::new("wayland-1")), None), None);
        assert_eq!(socket_path(None, Some(run)), None);
        assert_eq!(socket_path(Some(Path::new("")), Some(run)), None);
    }

    #[test]
    fn missing_socket_is_an_io_error() {
        let error = probe(Path::new("/nonexistent/telltale-test-socket")).unwrap_err();
        assert!(error.is_io());
    }
}
