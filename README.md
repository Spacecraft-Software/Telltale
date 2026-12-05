# Telltale

A *telltale* is the cockpit lamp that reports a system's state at a glance.
Telltale is a small, memory-safe indicator for Steelbore OS desktops and
window managers that shows **which display protocol the current graphical
session runs on**:

| State | Meaning |
|-------|---------|
| `wayland` | Wayland session, no X11 compatibility server available |
| `wayland_xwayland` | Wayland session with an XWayland display available |
| `x11` | X11 (Xorg) session |
| `unknown` | No display server could be identified |

Telltale checks what is actually reachable instead of trusting environment
variables. It then cross-checks the answer against logind and
`XDG_SESSION_TYPE`. When they disagree, it says so instead of showing a
confident wrong icon. It never contacts an X server while a Wayland socket
answers, so checking can never start an on-demand XWayland.

> **Status: pre-release.** Detection, the `telltale` command, the tray icon
> and the bar module work; packaging is not written yet. The full manual is
> `doc/telltale.texi` (`sh scripts/build-manual.sh info html`, then
> `info doc/telltale.info`). See
> the [PRD](https://github.com/Spacecraft-Software/Docs/blob/main/telltale/prd/PRD.md) (kept in the Docs repository) for the plan and [`CHANGELOG.md`](CHANGELOG.md) for
> progress.

Targets: Niri, Margo, LeftWM, COSMIC, GNOME and KDE Plasma.

## Usage

```nushell
cargo run -p telltale -- session get
cargo run -p telltale -- session get --json
cargo run -p telltale -- describe --json
cargo run -p telltale -- tray run
```

`tray run` shows the state as a tray icon on any StatusNotifierItem host
(KDE Plasma, COSMIC, Waybar, GNOME with the AppIndicator extension). Its menu
offers Re-detect and Quit; `SIGHUP` re-detects. Icons follow the Steelbore
theme (`--theme`, `SPACECRAFT_THEME`, or `/etc/steelbore/theme.toml`) and
`--icon-style color|symbolic|mono`; the same keys can go in
`$XDG_CONFIG_HOME/telltale/config.toml`:

```toml
icon_style = "symbolic"

[theme]
name = "tokyonight"
```

## Status bars

`telltale bar watch --style waybar|polybar|plain` prints one line at start-up
and one after each re-detection, and nothing else, so it costs nothing while
idle. Send `SIGHUP` to re-detect (`pkill -HUP -f 'telltale bar watch'`).

**Waybar** (Niri, Margo): add `"custom/telltale"` to a modules list, then:

```jsonc
"custom/telltale": {
  "exec": "telltale bar watch --style waybar",
  "return-type": "json",
  "restart-interval": 5
}
```

The CSS classes are the state slug (`wayland`, `wayland_xwayland`, `x11`,
`unknown`) plus `conflict` when the session's own claims disagree.

**ironbar:**

```toml
[[end]]
type = "script"
mode = "watch"
cmd = "telltale bar watch --style plain"
```

**Polybar** (LeftWM): colours follow the Steelbore theme, and `NO_COLOR`
removes them.

```ini
[module/telltale]
type = custom/script
exec = telltale bar watch --style polybar
tail = true
```

`session get` prints the state and every source Telltale consulted. On a
terminal it prints `field: value` lines; piped, or under `AI_AGENT`, it
prints one JSON document. `telltale schema` describes every command as JSON
Schema.

## Project posture

Telltale is a personal hobby project (Standard §5.1). It is offered in the
hope it is useful, without warranty, support commitment or roadmap promise.
Issues and pull requests are welcome; whether and when they are acted on is
at the maintainer's discretion. See [`CONTRIBUTING.md`](CONTRIBUTING.md) and
[`SECURITY.md`](SECURITY.md).

**Component systems (§13).** Each graphical deliverable declares one:

| Deliverable | Component system |
|-------------|------------------|
| Core tray indicator (`telltale tray run`) | None of its own: the host shell renders the StatusNotifierItem and its menu |
| COSMIC applet (v0.2) | COSMIC platform guidelines (libcosmic) |
| GNOME extension (v0.2) | GNOME HIG |

**Assurance category (§19): C — Standard.** A failure shows a wrong or
missing indicator for the current session, and re-running fixes it. Silent
wrongness is addressed by design: any disagreement between the probes and
the session's own claims is surfaced as `conflict`.

## Compliance

Conforms to The Steelbore Standard v2.14 — Category C, tailored (§3.3 PQC,
§10; see the register below).

| Clause | Status | Justification | Date |
|--------|--------|---------------|------|
| §3.3 PQC readiness | not-applicable | Telltale contains no cryptography and opens no network sockets | 2026-12-03 |
| §3.3 Sandboxing | not-applicable | No network-facing component | 2026-12-03 |
| §10 Key bindings (core) | not-applicable | The core binary binds no keys; the tray menu is rendered and navigated by the host shell | 2026-12-03 |
| §10 Key bindings (v0.2 applet and extension) | not-applicable | Neither binds application-specific keys; only toolkit-default focus navigation applies | 2026-12-03 |
| §13 Component system (core) | tailored | No widgets are drawn; the host renders the tray item and menu | 2026-12-03 |

## License

Telltale is free software under the GNU General Public License, version 3 or
later ([`LICENSE`](LICENSE)). Documentation is CC-BY-SA-4.0. Prior art is
credited in [`CREDITS.md`](CREDITS.md).

---

Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
— <https://Telltale.SpacecraftSoftware.org/>
