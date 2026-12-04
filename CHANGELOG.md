# Changelog

All notable changes to Telltale are recorded here. Dates are ISO 8601 (UTC).
The project follows semantic versioning once v0.1.0 is released.

## Unreleased

### Added

- `telltale-core`: session detection. Probes the Wayland socket with a
  `wl_display.sync` round trip, checks the local X socket, and asks the X
  server for the `XWAYLAND` extension only when no Wayland socket answers.
  Classifies into `wayland`, `wayland_xwayland`, `x11` or `unknown`, and
  cross-checks the result against logind and `XDG_SESSION_TYPE`, raising
  `conflict` when they disagree. A `DISPLAY` naming another host is never
  contacted. Reports an informational desktop slug.
- Repository foundation: licensing, REUSE metadata, posture files, agent
  context files and the CI pipeline.
