// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The error a probe or corroborator reports.

use std::backtrace::Backtrace;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// A probe or corroborator failed.
///
/// A failure never aborts detection: the source is treated as unavailable and
/// the error text is recorded in the result (TLT-SRS-031).
#[derive(Debug)]
pub struct ProbeError {
    kind: ErrorKind,
    context: &'static str,
    backtrace: Backtrace,
}

#[derive(Debug)]
enum ErrorKind {
    Io(std::io::Error),
    Protocol(String),
    Timeout,
    Upstream(Box<dyn Error + Send + Sync>),
}

impl ProbeError {
    pub(crate) fn io(context: &'static str, source: std::io::Error) -> Self {
        Self::with_kind(context, ErrorKind::Io(source))
    }

    pub(crate) fn protocol(context: &'static str, detail: impl Into<String>) -> Self {
        Self::with_kind(context, ErrorKind::Protocol(detail.into()))
    }

    pub(crate) fn timeout(context: &'static str) -> Self {
        Self::with_kind(context, ErrorKind::Timeout)
    }

    pub(crate) fn upstream(
        context: &'static str,
        source: impl Into<Box<dyn Error + Send + Sync>>,
    ) -> Self {
        Self::with_kind(context, ErrorKind::Upstream(source.into()))
    }

    fn with_kind(context: &'static str, kind: ErrorKind) -> Self {
        Self {
            kind,
            context,
            backtrace: Backtrace::capture(),
        }
    }

    /// Returns `true` when the failure was an operating-system I/O error.
    #[must_use]
    pub const fn is_io(&self) -> bool {
        matches!(self.kind, ErrorKind::Io(_))
    }

    /// Returns `true` when the peer answered with something unexpected.
    #[must_use]
    pub const fn is_protocol(&self) -> bool {
        matches!(self.kind, ErrorKind::Protocol(_))
    }

    /// Returns `true` when the peer did not answer in time.
    #[must_use]
    pub const fn is_timeout(&self) -> bool {
        matches!(self.kind, ErrorKind::Timeout)
    }
}

impl Display for ProbeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ErrorKind::Io(e) => write!(f, "{}: {e}", self.context)?,
            ErrorKind::Protocol(detail) => write!(f, "{}: {detail}", self.context)?,
            ErrorKind::Timeout => write!(f, "{}: no answer in time", self.context)?,
            ErrorKind::Upstream(e) => write!(f, "{}: {e}", self.context)?,
        }
        if let std::backtrace::BacktraceStatus::Captured = self.backtrace.status() {
            write!(f, "\n{}", self.backtrace)?;
        }
        Ok(())
    }
}

impl Error for ProbeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            ErrorKind::Io(e) => Some(e),
            ErrorKind::Upstream(e) => Some(e.as_ref()),
            ErrorKind::Protocol(_) | ErrorKind::Timeout => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_the_context() {
        let e = ProbeError::timeout("logind");
        assert!(e.is_timeout());
        assert!(e.to_string().starts_with("logind: no answer in time"));
    }

    #[test]
    fn io_errors_expose_their_source() {
        let e = ProbeError::io("wayland", std::io::Error::other("refused"));
        assert!(e.is_io());
        assert!(e.source().is_some());
    }
}
