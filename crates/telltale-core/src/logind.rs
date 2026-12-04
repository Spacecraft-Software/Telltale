// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The logind corroborator: the `Type` property of the caller's session.

use std::time::Duration;

use zbus::blocking::{Connection, Proxy, connection};
use zbus::zvariant::OwnedObjectPath;

use crate::error::ProbeError;

/// How long logind has to answer each call.
///
/// logind answers property reads in well under a millisecond. The D-Bus
/// default of 25 s would let a stuck system bus stall detection for that
/// long; a stuck bus now just leaves logind out of the corroboration.
const METHOD_TIMEOUT: Duration = Duration::from_millis(500);

const DESTINATION: &str = "org.freedesktop.login1";
const MANAGER_PATH: &str = "/org/freedesktop/login1";
const MANAGER_INTERFACE: &str = "org.freedesktop.login1.Manager";
const SESSION_INTERFACE: &str = "org.freedesktop.login1.Session";

/// logind's alias for "the caller's session, or else the user's display
/// session". Works from user services, which belong to no session.
const AUTO_SESSION_PATH: &str = "/org/freedesktop/login1/session/auto";

/// Reads `Session.Type` for `session_id` (from `XDG_SESSION_ID`), or for
/// logind's `auto` session when no id is given.
pub(crate) fn session_type(session_id: Option<&str>) -> Result<String, ProbeError> {
    let connection = connection::Builder::system()
        .and_then(|b| b.method_timeout(METHOD_TIMEOUT).build())
        .map_err(|e| map_zbus(e, "system bus"))?;
    let path = match session_id.filter(|id| !id.is_empty()) {
        Some(id) => session_path(&connection, id)?,
        None => OwnedObjectPath::try_from(AUTO_SESSION_PATH)
            .map_err(|e| ProbeError::upstream("logind session path", e))?,
    };
    let session = Proxy::new(&connection, DESTINATION, path, SESSION_INTERFACE)
        .map_err(|e| map_zbus(e, "logind session"))?;
    session
        .get_property::<String>("Type")
        .map_err(|e| map_zbus(e, "logind Session.Type"))
}

fn session_path(connection: &Connection, id: &str) -> Result<OwnedObjectPath, ProbeError> {
    let manager = Proxy::new(connection, DESTINATION, MANAGER_PATH, MANAGER_INTERFACE)
        .map_err(|e| map_zbus(e, "logind manager"))?;
    manager
        .call("GetSession", &(id,))
        .map_err(|e| map_zbus(e, "logind GetSession"))
}

fn map_zbus(error: zbus::Error, context: &'static str) -> ProbeError {
    match error {
        zbus::Error::InputOutput(io) if io.kind() == std::io::ErrorKind::TimedOut => {
            ProbeError::timeout(context)
        }
        other => ProbeError::upstream(context, other),
    }
}
