---
name: telltale
description: >
  Reports which display protocol the current Linux graphical session runs on:
  wayland, wayland_xwayland (Wayland with an XWayland display available), x11,
  or unknown. Use it before acting on anything that behaves differently under
  Wayland and X11 (screen capture, global shortcuts, input methods, xdotool-style
  automation, scaling), or to explain why an X11-only program fails to start.
  Read-only, no network, no privileges; `telltale session get --json` is the
  call to make.
license: GPL-3.0-or-later
---

# telltale

## Commands

| Command | Returns |
|---------|---------|
| `telltale session get --json` | The session state, the probe that decided it, a `conflict` flag, the desktop slug and every consulted source |
| `telltale describe --json` | The capability manifest and the resolved output profile |
| `telltale tray run` | A long-running tray indicator for people; not useful to agents. Exits 5 if one already runs |
| `telltale bar watch --style waybar\|polybar\|plain` | A line stream for status bars; prints once, then again on each `SIGHUP`. Use `session get` instead for one answer |
| `telltale schema [session get] [--provider anthropic\|openai\|gemini\|mcp]` | JSON Schema 2020-12 for every command, optionally wrapped as LLM tools |

Data commands print one JSON document, `{"metadata": {...}, "data": {...}}`,
when stdout is not a terminal or `AI_AGENT`/`AGENT` is set. Use
`--fields state,conflict` to trim the payload.

## Reading the answer

- `data.state` is the answer. `unknown` is a valid result (exit 0), for
  example on a text console or with a stripped environment.
- `data.conflict: true` means logind or `XDG_SESSION_TYPE` claims a different
  session type than the probes found. Treat the state as doubtful and say so;
  the disagreeing entries in `data.sources` carry `"disagrees": true`.
- `data.decided_by` names the probe: `wayland_socket`, `x_server` or
  `no_display`.

## Exit codes

`0` success · `1` internal error · `2` bad flag, argument or field ·
`3` `schema` asked for an unknown command · `5` another tray instance runs ·
`6` no D-Bus session bus · `7` no tray host before `--host-timeout`. Every non-zero exit writes one
JSON line to stderr: `{"error": {"code", "exit_code", "message", "hint",
"timestamp", "command", "docs_url"}}`. Run the `hint`; it is always a
complete command.

## Guarantees

- Never starts XWayland: the X server is not contacted while a Wayland
  socket answers.
- Never contacts a remote `DISPLAY` and never opens a network socket.
- Writes no files.

Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org> —
<https://Telltale.SpacecraftSoftware.org/>
