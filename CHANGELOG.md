# Changelog

All notable changes to Telltale are recorded here. Dates are ISO 8601 (UTC).
The project follows semantic versioning once v0.1.0 is released.

## Unreleased

### Added

- `telltale bar watch --style waybar|polybar|plain`: one line at start-up
  and one after each `SIGHUP` re-detection, nothing else. Waybar lines carry
  `text`, `alt`, `tooltip` and `class` (with `conflict` when claims
  disagree); Polybar lines are coloured from the resolved Steelbore theme,
  uncoloured under `NO_COLOR`. Exits 0 when the bar closes the pipe.
- `telltale tray run`: a StatusNotifierItem showing the session state as a
  W, W-with-x-badge, X or ? glyph on a theme-coloured tile, with the state in
  words in the title, tooltip and `IconAccessibleDesc`, conflicting sources
  in the tooltip, and a menu with Re-detect and Quit. Re-registers when the
  tray host restarts or appears late; `SIGHUP` re-detects; `SIGTERM`/`SIGINT`
  exit cleanly. A single instance per session owns
  `org.spacecraftsoftware.Telltale`; a native frontend can take the name
  over and the tray then exits. Exit codes 5 (another instance), 6 (no
  session bus) and 7 (no tray host before `--host-timeout`).
- `telltale-theme`: Steelbore theme resolution (Standard §11.6, all 21
  registered themes, high-contrast and mono variants) and run-time icon
  rendering in `color`, `symbolic` and `mono` styles. Palette values are
  read from the vendored `steelbore.toml`.
- Global `--theme`; `--verbose` reports the resolved theme.
- `telltale` command (CLI Standard v1.1.0): `session get`, `schema` (JSON
  Schema 2020-12, with `--provider anthropic|openai|gemini|mcp`) and
  `describe`. Every global flag; output-mode cascade with presence-based
  `AI_AGENT` detection; `json`, `jsonl`, `yaml` and `csv` formats; the
  `metadata` + `data` envelope; structured errors with runnable hints;
  control-character rejection; `--fields`. The `session get` contract is
  committed as `schema/session-get.v1.json`.
- `SKILL.md` describing the command surface for agents.
- `telltale-core`: session detection. Probes the Wayland socket with a
  `wl_display.sync` round trip, checks the local X socket, and asks the X
  server for the `XWAYLAND` extension only when no Wayland socket answers.
  Classifies into `wayland`, `wayland_xwayland`, `x11` or `unknown`, and
  cross-checks the result against logind and `XDG_SESSION_TYPE`, raising
  `conflict` when they disagree. A `DISPLAY` naming another host is never
  contacted. Reports an informational desktop slug.
- Repository foundation: licensing, REUSE metadata, posture files, agent
  context files and the CI pipeline.
