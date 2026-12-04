<!--
SPDX-FileCopyrightText: 2026 Mohamed Hammad & Spacecraft Software
SPDX-License-Identifier: CC-BY-SA-4.0
-->

# Telltale — PRD

MVP: M0–M5 — Telltale v0.1

| Field | Value |
|-------|-------|
| Project | **Telltale** (registry short code `TLT`, pending `PROJECTS.md` entry) |
| Document | Product Requirements Document, draft 1 |
| Date | 2026-12-03 |
| Status | Draft — requirements not yet baselined (pre-G1) |
| Maintainer | Mohamed Hammad — <Mohamed.Hammad@SpacecraftSoftware.org> |
| Website | <https://Telltale.SpacecraftSoftware.org/> |
| Standard | The Steelbore Standard v2.14; Spacecraft Software CLI Standard v1.1.0 |
| Software license | GPL-3.0-or-later (this document: CC-BY-SA-4.0) |
| Proposed category | **C — Standard** (see [Assurance](#9-assurance-category-and-tailoring)) |

> **Name (§2).** A *telltale* is the cockpit indicator lamp that reports a
> system's state at a glance. The name says what the program is for and how
> small it is, and it leaves room for more indicators later.

---

## 1. Overview

Telltale is a small, memory-safe system-tray indicator for Steelbore OS
desktops and window managers. It shows **which display protocol the current
graphical session runs on**, as one of four states:

| State slug | Meaning | Glyph |
|------------|---------|-------|
| `wayland` | Wayland session, no X11 compatibility server available | **W** |
| `wayland_xwayland` | Wayland session with an XWayland display available | **W** + small **x** badge |
| `x11` | X11 (Xorg) session | **X** |
| `unknown` | No display server could be identified (text console, broken environment) | **?** |

v0.1 ships as **one independent, pure-Rust binary** that provides three ways
to see the answer:

1. **A tray icon** using the freedesktop StatusNotifierItem (SNI) protocol.
2. **A status-bar module** that prints a line for Waybar, Polybar and plain-text bars.
3. **A CLI** (`telltale session get --json`) for scripts and AI agents.

v0.2 adds a **native COSMIC panel applet** (Rust, libcosmic) and a **native
GNOME Shell extension** (TypeScript). v0.3 adds a **focused-window
indicator**: whether the focused window is native Wayland or running through
XWayland.

### 1.1 Prior art

[`injcristianrojas/waylandorx11`](https://github.com/injcristianrojas/waylandorx11)
is a GNOME Shell extension that shows a Wayland or X.Org icon in the top bar.
It was built for people switching sessions to work around screen-sharing
problems. Telltale keeps that idea and changes five things:

- it runs on any SNI host, not only GNOME;
- it is written in Rust;
- it shows four states instead of two;
- it checks its answer against more than one source;
- it gives the same answer to scripts and agents as structured data.

No code is taken from that project. Because the idea is borrowed, the
project is credited in `CREDITS.md` (§15.3 "named prior art" trigger,
TLT-SRS-014).

---

## 2. Needs

> §20.1 — why the software exists. These are the validation targets (§21.5).

| ID | Need |
|----|------|
| `TLT-NEED-001` | As a Steelbore OS user, I want to see at a glance whether my session is Wayland or X11, so that I can predict how screen sharing, global shortcuts, input methods and scaling will behave. |
| `TLT-NEED-002` | As a user on Wayland, I want to know whether X11 programs can run at all (XWayland available), so that I know whether a legacy program will start. |
| `TLT-NEED-003` | As the Steelbore OS maintainer, I want one program that works on Niri, Margo, LeftWM, COSMIC, GNOME and KDE Plasma without per-desktop code, so that I maintain one codebase for v0.1. |
| `TLT-NEED-004` | As a script author or AI agent, I want the same answer as structured, versioned data, so that automation can branch on it without screen-scraping. |
| `TLT-NEED-005` | As a user, I want the indicator to cost nothing noticeable in memory, CPU, battery or privacy, so that it can run all session long. |
| `TLT-NEED-006` | As a user of a screen reader or with low vision, I want the state conveyed in words and in high contrast, so that I am not shut out. |
| `TLT-NEED-007` | As a COSMIC or GNOME user, I want the indicator to look and behave like a native panel element, so that it fits the desktop (v0.2). |
| `TLT-NEED-008` | As a user on Wayland, I want to know whether the window I am using is native Wayland or running through XWayland, so that I can explain blurry scaling, broken shortcuts or failed screen capture (v0.3). |

**Constraints that will not be traded away:** memory-safe implementation
(Rust; TypeScript only where the GNOME Shell JavaScript runtime requires it),
no network access, no telemetry, no root privileges, no dependency on GTK or
Qt in the core binary.

---

## 3. Goals and non-goals

### 3.1 Goals (v0.1)

- Correct four-state classification on all six target environments.
- Display through SNI, through bar modules, and through the CLI, all from one binary.
- An answer that has been cross-checked: when sources disagree, the user and
  the JSON output are told, rather than shown a confident wrong icon.
- Zero idle CPU (event-driven only) and a small memory footprint.

### 3.2 Non-goals

- Switching sessions, or starting or stopping XWayland.
- Per-desktop plugins in v0.1 (the COSMIC and GNOME ones come in v0.2; none are
  planned for Plasma, Niri, Margo or LeftWM).
- A required XEmbed (legacy X11 tray) implementation. LeftWM is served by the
  bar module, or by an SNI→XEmbed bridge such as `snixembed` (see §4). An
  XEmbed backend may be added as an **optional** feature limited to the `x11`
  state (TLT-SRS-084, TLT-SRS-085; decision D-8).
- Windows, macOS, BSD or Redox support.
- Any network feature.

---

## 4. Target environments

| Target | Session types | v0.1 display path | v0.2 native | v0.3 focused window (preliminary research, §8) |
|--------|---------------|-------------------|-------------|------------------------------------------|
| **Niri** | Wayland only; X11 programs run through `xwayland-satellite` | SNI through the bar's tray (Waybar, ironbar), or `bar watch --style waybar` | — | **Feasible with a heuristic.** Niri's IPC (`niri msg --json focused-window`, the `niri-ipc` crate) has no XWayland flag. X11 windows show up with the PID of the `xwayland-satellite` process, so comparing PIDs is a candidate method. |
| **Margo** | Wayland only (Rust + Smithay compositor, `kenanpelit/margo`) | SNI through its shell or a bar, or `bar watch` | — | **Unconfirmed.** `mctl` / `$MARGO_SOCKET` stream JSON client state; whether an `xwayland` field exists has not been verified. Spike required. |
| **LeftWM** | X11 only | `bar watch --style polybar` (Polybar has no SNI support), SNI through a bar that has it, or SNI bridged to an XEmbed tray by `snixembed`. Optional: `tray run --backend xembed` | — | Not applicable (X11 session: every window is X11). |
| **COSMIC** | Wayland only | SNI through the status-area applet | **Native applet (Rust, libcosmic)** | **Unconfirmed.** `cosmic-toplevel-info` and `ext-foreign-toplevel-list` do not expose the client type. Candidate: the X11-side focus heuristic. Spike required. |
| **GNOME** | Wayland (GNOME 50 removed the X11 session) | SNI through the AppIndicator extension (Steelbore OS ships it enabled) | **Native Shell extension (TypeScript)** | **Feasible.** Inside the Shell, `Meta.Window` reports its client type (Wayland or X11). Exposed to the CLI by the v0.2 extension over D-Bus. |
| **KDE Plasma** | Wayland, or X11 until Plasma 6.8 removes it | SNI (native host) | — | **Feasible.** A KWin script loaded over D-Bus (the pattern `kdotool` uses) can read the active window. The exact property that marks an XWayland window still has to be pinned down in the spike. |

> [!NOTE]
> Correction to the earlier discussion: Margo is a Rust/Smithay compositor,
> not a dwl derivative. MangoWC (`mango`) is the wlroots/dwl-style project it
> draws on. **Open decision D-3** confirms which one Steelbore OS ships.

---

## 5. Design record

> This section records design decisions (G2 material). These decisions are not
> requirements: they can change without the requirements changing (§20.5).

### 5.1 Architecture

```mermaid
flowchart LR
  subgraph core["telltale-core (library crate)"]
    P["Probes: Wayland socket, X11 socket, XWAYLAND extension"]
    C["Corroborators: logind Session.Type, XDG_SESSION_TYPE"]
    K["Classifier (pure function)"]
    T["Theme resolver (§11.6)"]
    I["Icon renderer"]
    P --> K
    C --> K
  end
  subgraph bin["telltale (binary crate)"]
    CLI["CLI: session get, schema, describe"]
    TRAY["tray run (SNI over D-Bus)"]
    BAR["bar watch (Waybar / Polybar / plain)"]
  end
  K --> CLI
  K --> TRAY
  K --> BAR
  T --> I --> TRAY
  T --> BAR
  subgraph v02["v0.2"]
    COS["telltale-cosmic (libcosmic applet)"]
    GN["GNOME extension (TypeScript)"]
  end
  K --> COS
  CLI -- "session get --json" --> GN
```

**Workspace layout**

| Crate / directory | Kind | Contents |
|-------------------|------|----------|
| `crates/telltale-core` | library | Probes, classifier, result model, theme resolution, icon rendering. No I/O in the classifier. |
| `crates/telltale` | binary | CLI, tray daemon, bar module. |
| `crates/telltale-cosmic` | binary (v0.2) | COSMIC panel applet. |
| `gnome-extension/` | TypeScript (v0.2) | `telltale@spacecraftsoftware.org` Shell extension. |
| `doc/telltale.texi` | Texinfo | Manual, including the Needs, Requirements and Interfaces nodes. |
| `packaging/` | Packaging | `guix.scm`, `default.nix`, `PKGBUILD`. |

**Candidate dependencies.** Each is subject to `cargo audit` and
`cargo deny` before it enters the lockfile (§24.2).

| Concern | Candidate | Note |
|---------|-----------|------|
| CLI parsing | `clap` (derive) | |
| Serialization | `serde`, `serde_json`, `toml` | |
| Time | `jiff` | UTC `Timestamp` only (§14) |
| D-Bus | `zbus` | logind, the portal settings, and the well-known name |
| SNI | `ksni` | Pure Rust over `zbus`; no libappindicator, GTK or C code |
| Wayland probe | `wayland-client` | Connects and does one round-trip, then disconnects |
| X11 probe | `x11rb` (pure-Rust connection) | Used only when no Wayland socket is reachable, and by the optional XEmbed backend (`x11` state only) |
| Icon rendering | `tiny-skia` | Pure Rust; draws the state glyphs at run time for any theme |
| Errors | `thiserror` (core), `anyhow` (binary) | M-ERRORS-CANONICAL-STRUCTS / M-APP-ERROR |

### 5.2 Detection algorithm

Telltale **probes what is actually reachable** and then **corroborates the
result** with what the session claims about itself. The probes decide the
classification. The session's claims can only raise a `conflict` flag.

> [!IMPORTANT]
> logind's `Type` alone is not reliable: a compositor or `startx` launched
> from a text console leaves the session typed `tty`. Environment variables can
> be stale or stripped (for example in user services). That is why the probes
> decide and the claims only corroborate.

| # | Wayland socket reachable | X display socket exists | X server advertises `XWAYLAND` | State |
|---|--------------------------|-------------------------|-------------------------------|-------|
| 1 | yes | no | (not probed) | `wayland` |
| 2 | yes | yes | (not probed — see note) | `wayland_xwayland` |
| 3 | no | yes, server reachable | yes | `wayland_xwayland` |
| 4 | no | yes, server reachable | no | `x11` |
| 5 | no | no, or server unreachable | — | `unknown` |

- **Note on rows 1–2.** While a Wayland socket is reachable, Telltale never
  connects to the X server. On-demand XWayland (GNOME, KDE, and Niri with
  `xwayland-satellite`) would otherwise *start* XWayland just because
  Telltale looked. In this case "XWayland available" means the X socket named
  by `DISPLAY` exists.
- **Row 3** covers a Wayland session whose environment lost `WAYLAND_DISPLAY`:
  the X server identifies itself as XWayland.
- **Corroboration.** logind `Session.Type` (through `XDG_SESSION_ID`, or the
  caller's session) and `XDG_SESSION_TYPE` are read. If either names `wayland`
  or `x11` and disagrees with the probe result, `conflict` is set to `true`
  and the tooltip says so. The value `tty` or an unset value counts as no
  claim, not as disagreement.
- **Remote displays.** Only a local `DISPLAY` (`:N`, `:N.S`, `unix:N` or
  `unix:N.S`) counts as an X display. Any value naming a host, such as
  `localhost:10.0` from SSH X forwarding, is treated as no X display. The
  detector never connects to it, which keeps the binary on `AF_UNIX` sockets
  only (TLT-SRS-074), and the result records the reason. A forwarded display
  says nothing about the local session, so `unknown` (or `wayland` when a
  Wayland socket is reachable) is the correct answer.
- **Desktop identity (informational).** The result also names the running
  desktop or compositor as a lowercase slug (`niri`, `gnome`, `kde`, …),
  taken from the first entry of `XDG_CURRENT_DESKTOP`, then
  `DESKTOP_SESSION`, then compositor IPC variables such as `NIRI_SOCKET` and
  `MARGO_SOCKET`, otherwise `unknown`. It feeds the tooltip ("Wayland · Niri")
  and, in v0.3, the choice of focused-window backend. It never affects the
  state or `conflict`.
- **Known limitation.** A Wayland compositor nested inside an X11 session
  classifies as row 2. The corroborators (`x11`) raise `conflict`, so the
  answer is never silently wrong.
- **Re-detection** happens at start-up, on `SIGHUP`, on the tray's "Re-detect"
  menu entry, and when logind signals a `Type` property change. There is no
  polling. The session type does not change during a session.

### 5.3 Concurrency decision (§3.2)

**A serial, single-threaded event loop is chosen deliberately.**

- **Why serial is enough.** The work is one classification taking
  milliseconds, followed by waiting on D-Bus and signals. No part of it is
  CPU-bound or parallelizable. A thread pool would add synchronization,
  wakeups and memory for no throughput gain. This contradicts no Priority 1
  requirement.
- **Which executor.** The tray uses one single-threaded async executor (Tokio
  `current_thread`, or `async-io`, which `zbus` supports natively). The choice
  is decided at G2 by measured binary size and RSS against the §6 budgets.
- **Expected scaling.** Not applicable: the workload is constant and below
  1 ms of CPU per event.
- **Benchmark strategy.** `criterion` for the classifier, `hyperfine` for the
  cold start of `session get`, and context-switch counting for idle behaviour.

### 5.4 Visual design (§11, §12, §13, §18)

- **Palette.** Steelbore Modern (`steelbore`) is the default. All 21 themes in
  the §11.6.1 registered set are supported through the two-stage resolver:
  - **Stage 1:** `--theme` / config → `SPACECRAFT_THEME` →
    `/etc/steelbore/theme.toml` (or the `$XDG_CONFIG_HOME` file) → portal
    `color-scheme` → `steelbore`.
  - **Stage 2:** pinned variant → `NO_COLOR` ⇒ `steelbore-mono` → §18.1
    accessible mode ⇒ `-high-contrast` → portal `contrast` ⇒ `-high-contrast`.
- **Values are read, never retyped.** `steelbore.toml` is vendored from the
  `steelbore-color-palette` skill and compiled into const tables by `build.rs`.
  No hex literal appears in Rust or TypeScript source (§11.4).
- **Icon construction.** Each colored icon is a rounded tile filled with the
  theme's `background` token and carries the state glyph:

  | State | Glyph color token |
  |-------|-------------------|
  | `wayland` | `accent` |
  | `x11` | `structure` |
  | `wayland_xwayland` badge | `warning` |
  | `unknown` | `foreground` |

  Drawing on the canvas tile makes contrast **independent of the host panel's
  color**. Glyph shapes differ per state, so color is never the only carrier of
  meaning (§18.2.1).
- **Icon styles.** `color` (default), `symbolic` (monochrome, recolored by the
  host; GNOME convention), and `mono`. They are rendered at 16, 22, 24, 32 and
  48 px as SNI `IconPixmap`, and also installed to the `hicolor` theme for
  hosts that prefer `IconName`.
- **Original artwork.** The Wayland and X.Org logos are not used. This avoids
  trademark questions and keeps the glyphs legible at 16 px.
- **Component systems (§13).**
  - **Core tray:** host-rendered. The SNI menu is drawn by the host shell
    through `com.canonical.dbusmenu`, so Telltale draws no widgets of its own.
  - **v0.2 COSMIC applet:** COSMIC platform HIG (libcosmic).
  - **v0.2 GNOME extension:** GNOME HIG.

  See **open decision D-6**.
- **Typography (§12).** Text-mode output uses no fonts of its own. The manual
  and HTML output use Share Tech Mono and Inconsolata.

### 5.5 CLI surface (CLI Standard v1.1.0)

```
telltale session get            Classify the current session      (data; --json)
telltale tray run [--backend B] Run the tray indicator; B = sni (default) | xembed (optional, x11 only)
telltale bar watch --style S    Stream bar lines: waybar|polybar|plain
telltale schema [--provider P]  JSON Schema 2020-12; P = anthropic|openai|gemini|mcp
telltale describe               Capability manifest and resolved output profile
telltale window get             Focused-window client type          (v0.3)
```

- **Command structure.** Noun-verb. Fewer than 10 subcommands, so no MCP
  server is required (CLI Standard rule 8).
- **`--provider`, not `--format`.** `--provider` replaces the Agentic CLI's
  suggested `schema --format anthropic|…`, because CLI Standard §3 fixes the
  global `--format` set (`json`, `jsonl`, `yaml`, `csv`, `explore`). The
  structural Standard wins on conflict.
- **`bar watch`.** Its stdout protocol is chosen by `--style`. Each style is a
  versioned interface in the ICD.
- **Tool-specific exit codes** (documented in `telltale schema`):

  | Code | Name | Meaning |
  |------|------|---------|
  | 6 | `BUS_UNAVAILABLE` | No D-Bus session bus (`tray run`, corroboration) |
  | 7 | `NO_TRAY_HOST` | No StatusNotifierWatcher appeared before `--host-timeout` expired |

  An `unknown` classification is valid data and exits **0**.
- **Example `session get --json` payload** (compact on non-TTY; pretty-printed
  here for reading):

```json
{
  "metadata": {
    "tool": "telltale",
    "version": "0.1.0",
    "command": "telltale session get",
    "timestamp": "2026-12-03T03:39:41Z",
    "schema_version": "1"
  },
  "data": {
    "state": "wayland_xwayland",
    "decided_by": "wayland_socket",
    "conflict": false,
    "desktop": "niri",
    "wayland_display": "wayland-1",
    "x_display": ":0",
    "sources": [
      { "name": "wayland_socket", "value": "reachable" },
      { "name": "x_socket", "value": "present" },
      { "name": "logind_type", "value": "wayland" },
      { "name": "xdg_session_type", "value": "wayland" }
    ]
  }
}
```

### 5.6 Bar integration snippets (manual material)

```jsonc
// Waybar (Niri, Margo) — "custom/telltale"
{ "exec": "telltale bar watch --style waybar", "return-type": "json", "restart-interval": 5 }
```

```ini
; Polybar (LeftWM)
[module/telltale]
type = custom/script
exec = telltale bar watch --style polybar
tail = true
```

### 5.7 Autostart

- **Portable default.** An XDG autostart entry (`telltale-tray.desktop`), which
  does not depend on systemd.
- **Per-target snippets** in the manual, for example Niri
  `spawn-at-startup "telltale" "tray" "run"` and the LeftWM `up` script.
- **A systemd user unit is packaged** (TLT-SRS-113), bound to
  `graphical-session.target` and not enabled by default, so non-systemd
  targets lose nothing.
- **No duplicate indicators.** The native COSMIC applet and GNOME extension
  take over the bus name `org.spacecraftsoftware.Telltale` (TLT-SRS-127,
  TLT-SRS-138). `tray run` lets its name be taken and exits cleanly when it
  loses it (TLT-SRS-083). If it starts after a native frontend, the existing
  single-instance guard stops it (TLT-SRS-070). No per-desktop autostart logic
  is needed.

---

## 6. Resource budgets (§22)

> Category C should declare budgets. Telltale declares them in full because
> TLT-NEED-005 is a core need. The ceilings are fixed **before** code (§22.2).

| Resource | Ceiling | Measured by |
|----------|---------|-------------|
| Stripped `telltale` binary (release, as packaged) | 4.0 MiB | Artifact size in CI |
| Cold start of `telltale session get --json` | 25 ms median | `hyperfine --warmup 3 -N` |
| Peak RSS, `tray run`, idle after registration | 12 MiB | `/proc/<pid>/status` `VmHWM` |
| Idle wakeups, `tray run`, 600 s with no events | ≤ 5 voluntary context switches | `/proc/<pid>/status` delta |

- **Reference machine.** To be named at G2 (open decision D-4): CPU model, core
  count, RAM, storage class, Steelbore OS Bravais revision.
- **Reference workload.** A committed environment fixture per state, plus the
  idle tray scenario.
- **Build flags (§3.2, §3.2.1).** The release profile applies `lto = "fat"`,
  `codegen-units = 1`, `strip = true` and `panic = "abort"`, each noted in
  `Cargo.toml`. `-C target-cpu=native` is **disabled in packaged builds** (with
  the reason noted): packages must run on any x86-64 or aarch64 machine. It
  stays available for local builds through a documented profile.

---

## 7. Interface inventory (§23.1)

| Interface | Class | Stability | Consumers |
|-----------|-------|-----------|-----------|
| CLI subcommands, flags, exit codes | Command-line surface | stable from v0.1 | Users, scripts, agents |
| `session get` JSON (`schema_version` 1) | Machine-readable output | stable | GNOME extension (v0.2), scripts, agents |
| `bar watch --style waybar` line protocol | Machine-readable output | stable | Waybar, ironbar |
| `bar watch --style polybar` line protocol | Machine-readable output | stable | Polybar |
| `bar watch --style plain` line protocol | Machine-readable output | stable | Any bar |
| SNI item: `org.kde.StatusNotifierItem` and `com.canonical.dbusmenu` | IPC | stable | SNI hosts |
| XEmbed tray icon via `_NET_SYSTEM_TRAY_S<n>` (optional backend) | IPC | stable if shipped | XEmbed trays (Polybar `internal/tray`, stalonetray, trayer) |
| Bus name `org.spacecraftsoftware.Telltale` | IPC | stable | Single-instance guard; hand-over to native frontends; v0.3 window interface |
| `$XDG_CONFIG_HOME/telltale/config.toml` | Configuration format | stable | Users |
| `/etc/steelbore/theme.toml` (read only) | Configuration format | stable (owned by Steelbore OS) | Theme resolver |
| `SPACECRAFT_THEME`, `SPACECRAFT_A11Y`, `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR`, `TERM`, `AI_AGENT`, `AGENT`, `CI`, `WAYLAND_DISPLAY`, `DISPLAY`, `XDG_SESSION_TYPE`, `XDG_SESSION_ID`, `XDG_RUNTIME_DIR`, `XDG_CURRENT_DESKTOP`, `DESKTOP_SESSION`, `NIRI_SOCKET`, `MARGO_SOCKET` | Environment variables | stable | — |

The full ICD lives in `doc/telltale.texi`, `@node Interfaces`, with committed
JSON Schemas under `schema/`.

---

## 8. Focused-window research summary (input to M8)

Research done on 2026-12-03 from public sources. Every "unconfirmed" row
becomes a spike in M8.

| Compositor | Mechanism | Confidence |
|------------|-----------|------------|
| GNOME | `Meta.Window` client type inside the Shell, so the v0.2 extension is the natural backend | High |
| KDE Plasma | KWin script over D-Bus (`org.kde.KWin` scripting API, as `kdotool` does) reading the active window | Medium: the property that marks XWayland must be confirmed |
| Niri | `niri-ipc` focused-window PID compared against the `xwayland-satellite` PID | Medium: a heuristic, which breaks if several satellites run |
| COSMIC | Protocols hide the client type. Candidate: XWayland-side `_NET_ACTIVE_WINDOW` / input focus set by Smithay's X11 window manager | Low |
| Margo | `mctl` / `$MARGO_SOCKET` JSON; an `xwayland` field is reported but unverified | Low |
| Generic fallback | X11-side focus heuristic (`GetInputFocus` / `_NET_ACTIVE_WINDOW` on the XWayland root) | Low; must never trigger an on-demand XWayland start |

**Rule for v0.3.** A backend that cannot say for certain returns `unknown`
with a reason. Telltale never guesses (TLT-SRS-141).

---

## 9. Assurance category and tailoring

**Proposed: Category C — Standard** (§19.1). If Telltale fails, the result is
a wrong or missing indicator for the current session; re-running fixes it.

> [!WARNING]
> §19.1 says that **silent wrongness raises a project to Category B.** Telltale
> addresses this by design: the classification comes from probes of what is
> actually reachable, and any disagreement from logind or the environment is
> surfaced as `conflict` (TLT-SRS-029). So a wrong answer does *not* look like
> a right one. If you reject this argument, the category becomes B and adds
> three obligations: a Texinfo SRS (already planned), at least 80% coverage
> with fuzzing, and mutation testing. **Open decision D-1.**

**Conformance claim (draft, README):**
`Conforms to The Steelbore Standard v2.14 — Category C, tailored (§3.3 PQC, §10; see README "Compliance").`

**Tailoring register (draft, README "Compliance" section):**

| Clause | Status | Justification | Date |
|--------|--------|---------------|------|
| §3.3 PQC readiness | not-applicable | Telltale contains no cryptography and opens no network sockets | 2026-12-03 |
| §3.3 Sandboxing | not-applicable | No network-facing component | 2026-12-03 |
| §10 Key bindings (core) | not-applicable | The core binary binds no keys; the tray menu is rendered and navigated by the host shell | 2026-12-03 |
| §10 Key bindings (v0.2 applet/extension) | not-applicable | Both bind no application-specific keys; only toolkit-default focus navigation applies | 2026-12-03 |
| §13 Component system (core) | tailored | No widgets drawn; the host renders the SNI menu (see D-6) | 2026-12-03 |

**Obligations taken on beyond the Category C minimum:**
- a Texinfo requirements node;
- a CI traceability matrix (§21.3);
- full budgets (§22);
- an ICD (§23).

---

## 10. Risks

| # | Risk | Mitigation |
|---|------|------------|
| K-1 | GNOME without the AppIndicator extension shows no SNI icon | Steelbore OS enables the extension by default; v0.2 native extension; documented in the manual |
| K-2 | Probing X under Wayland starts on-demand XWayland | Never connect to X while a Wayland socket is reachable (TLT-SRS-026) |
| K-3 | A tray host restart (for example Waybar reload) orphans the icon | Watch `NameOwnerChanged` and re-register (TLT-SRS-066) |
| K-4 | The name `telltale` is taken on crates.io, or collides with the "Telltale Games" trademark | Check before G1 (D-2); fallback crate name `telltale-indicator` |
| K-5 | Plasma 6.8 and GNOME 50 removing X11 make `x11` rare outside LeftWM | Expected; the four-state model and the v0.3 window indicator keep the tool useful |
| K-6 | Focused-window detection on Niri, COSMIC and Margo turns out infeasible | Return `unknown` with a reason; never guess |
| K-7 | The optional XEmbed backend, run under Wayland, would hold an X connection and keep XWayland alive | Refuse the backend in every state except `x11` (TLT-SRS-085) |
| K-8 | A GNOME extension installed from extensions.gnome.org without the `telltale` binary would show `unknown` forever | In-Shell fallback classification (TLT-SRS-134) |

---

## 11. Open decisions

| ID | Decision | Recommendation |
|----|----------|----------------|
| D-1 | Assurance category: C (cross-check argument) or B | **C** |
| D-2 | Confirm `telltale` is free on crates.io and register `TLT` in `PROJECTS.md` | Check before G1 |
| D-3 | Which compositor "Margo" refers to: `kenanpelit/margo` (Smithay) or MangoWC | Confirm |
| D-4 | Name the §22.4 reference machine | Main Bravais workstation |
| D-5 | GNOME extension data source for v0.2 session state: subprocess `telltale session get --json` (one classifier) or native GJS reimplementation | **Subprocess**, with an in-Shell fallback when the binary is missing (TLT-SRS-134) |
| D-6 | §13 declaration: one system per deliverable (host / COSMIC HIG / GNOME HIG), recorded as tailoring | **Per deliverable** |
| D-7 | Rename the repository directory `waylandx11` to `telltale` | Yes |
| D-8 | XEmbed tray backend for LeftWM and other XEmbed-only trays | **Decided 2026-12-03:** optional, `x11` state only (TLT-SRS-084, TLT-SRS-085) |

---

## 12. Requirements and milestones

> **Convention.** Items use the §20.3 identifiers `TLT-SRS-NNN` and follow the
> §20.6 sentence pattern. Each item's attributes line gives the Need or Source,
> Priority, Verification method (§21.1) and Status. All statuses are `draft`
> until G1, when the set is baselined into `doc/telltale.texi`
> (`@node Requirements`) and this file becomes the tracking document only
> (§17.5, §20.1). Identifiers are permanent and never reused.

## M0 — Project foundation

- [x] TLT-SRS-001 The repository shall carry the GPL-3.0-or-later text in a root `LICENSE` file, with `LICENSES/GPL-3.0-or-later.txt` as a symlink to it.
  *Source:* §4.1, §4.3 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* one canonical license text, never two copies.
- [ ] TLT-SRS-002 The CI pipeline shall fail when `reuse lint` reports any file without SPDX copyright and license information.
  *Source:* §4.3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* REUSE compliance must be gated, not remembered.
- [x] TLT-SRS-003 The repository root shall contain `README.md`, `NOTICE`, `CONTRIBUTING.md`, `SECURITY.md` and `CHANGELOG.md`.
  *Source:* §5.2, §26.1, §23.3 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* required posture and support files.
- [x] TLT-SRS-004 The repository root shall contain a version-controlled `AGENTS.md`, plus a `CLAUDE.md` that consists of an `@AGENTS.md` import and Claude-only content.
  *Source:* §5.7 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* one source of truth for coding agents.
- [ ] TLT-SRS-005 The repository root shall contain a `SKILL.md` describing the Telltale CLI capability surface.
  *Source:* CLI Standard rule 4 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* agents discover the CLI without reading source.
- [ ] TLT-SRS-006 The CI pipeline shall fail when any tracked text file contains a CR byte, a UTF-8 BOM, or lacks a final newline.
  *Source:* §6.5 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* consistent text format across platforms.
- [ ] TLT-SRS-007 The `README.md`, `AGENTS.md` and `PROJECTS.md` entries shall each declare the same assurance category.
  *Source:* §19.2 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* the category determines the evidence owed.
- [x] TLT-SRS-008 The `README.md` shall carry the §19.6 conformance claim and a "Compliance" section holding the tailoring register.
  *Source:* §19.5, §19.6 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* tailoring is written once and reviewed at G3.
- [x] TLT-SRS-009 The `README.md` shall declare the component system of each graphical deliverable beside the posture section.
  *Source:* §13 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* design-system choice is explicit.
- [x] TLT-SRS-010 The CI pipeline shall run `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked -- -D warnings` with the `clippy::unwrap_used` and `clippy::expect_used` lints denied in non-test code, `cargo test`, `cargo audit` and `cargo deny check` on every push.
  *Source:* §3.1, §3.3, §24.2, spacecraft-rust-guidelines · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* quality and dependency gates on every change; "no panic on fallible input" is enforced mechanically. A proven invariant may carry `#[expect(clippy::expect_used, reason = "…")]`, so every exception is named and reviewed.
- [ ] TLT-SRS-011 The repository shall commit `Cargo.lock`, `rust-toolchain.toml` and `flake.lock`.
  *Source:* §24.2, §25.1 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* builds reproducible from the baseline.
- [x] TLT-SRS-012 The `Cargo.toml` release profile shall carry a comment for every applied and every disabled optimization flag, with the reason for each disabled flag.
  *Source:* §3.2, §3.2.1 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* flag state is traceable at build time.
- [ ] TLT-SRS-013 The CI pipeline shall generate the requirement traceability matrix and fail when a baselined requirement has no evidence marker or a marker cites an unknown identifier.
  *Source:* §21.3 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* orphaned requirements and stale markers are caught mechanically.
- [x] TLT-SRS-014 The repository root shall contain a `CREDITS.md` that credits `injcristianrojas/waylandorx11` with its name, author, license, source URL and scope.
  *Source:* §15.3 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* named prior art whose idea was borrowed triggers §15.3 even though no code is copied.

## M1 — Session detection core

- [x] TLT-SRS-020 When a Wayland compositor socket is reachable and no X11 display socket exists for `DISPLAY`, the classifier shall report the state `wayland`.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* truth-table row 1.
- [x] TLT-SRS-021 When a Wayland compositor socket is reachable and the X11 display socket named by `DISPLAY` exists, the classifier shall report the state `wayland_xwayland`.
  *Need:* TLT-NEED-002 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* truth-table row 2.
- [x] TLT-SRS-022 When no Wayland socket is reachable and the reachable X server advertises the `XWAYLAND` extension, the classifier shall report the state `wayland_xwayland`.
  *Need:* TLT-NEED-002 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* truth-table row 3; covers a stripped `WAYLAND_DISPLAY`.
- [x] TLT-SRS-023 When no Wayland socket is reachable and the reachable X server does not advertise the `XWAYLAND` extension, the classifier shall report the state `x11`.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* truth-table row 4.
- [x] TLT-SRS-024 When neither a Wayland socket nor an X server is reachable, the classifier shall report the state `unknown`.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* truth-table row 5; no guessing.
- [x] TLT-SRS-025 The classifier shall return exactly one of the four states for every combination of probe outcomes.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Analysis (exhaustive enumeration of the probe-outcome space) · *Status:* draft — *Rationale:* totality of the state model.
- [ ] TLT-SRS-026 The detector shall not open a connection to an X server while a Wayland socket is reachable.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test (syscall trace) · *Status:* draft — *Rationale:* looking must not launch on-demand XWayland.
- [x] TLT-SRS-027 The detector shall read the logind `Session.Type` property of the caller's session as corroborating evidence.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* an independent source for cross-checking.
- [x] TLT-SRS-028 The detector shall read the `XDG_SESSION_TYPE` environment variable as corroborating evidence.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* a second independent source.
- [x] TLT-SRS-029 When a corroborating source reports `wayland` or `x11` and that value disagrees with the classified state, the detector shall set `conflict` to `true` in its result.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* a wrong answer must not look like a right one (§19.1).
- [x] TLT-SRS-030 The detector shall record in its result the source that decided the state and the value reported by each consulted source.
  *Need:* TLT-NEED-004 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* the answer is explainable and auditable.
- [x] TLT-SRS-031 When a probe or corroborator fails with an error, the detector shall treat that source as unavailable and record the error text in the result.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* graceful degradation instead of a crash (§3.1).
- [x] TLT-SRS-032 The detector shall complete classification without panicking for any value of the environment variables it reads, including non-UTF-8 values.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test (property-based) · *Status:* draft — *Rationale:* untrusted input never panics (§3.1).
- [ ] TLT-SRS-033 The classifier shall complete one classification within 10 ms median on the reference machine, excluding process start.
  *Need:* TLT-NEED-005 · *Priority:* expected · *Verify:* Test (criterion) · *Status:* draft — *Rationale:* re-detection is imperceptible.
- [x] TLT-SRS-034 The detector shall record in its result a `desktop` slug taken from `XDG_CURRENT_DESKTOP`, then `DESKTOP_SESSION`, then compositor IPC variables, or `unknown` when none is set, without letting it change the state or `conflict`.
  *Need:* TLT-NEED-001, TLT-NEED-004 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* richer tooltip and agent data; selects the v0.3 focused-window backend.
- [ ] TLT-SRS-035 When `DISPLAY` has any form other than `:N`, `:N.S`, `unix:N` or `unix:N.S`, the detector shall treat the X display as absent, open no connection to it, and record the value `remote` with the reason in the result.
  *Need:* TLT-NEED-001, TLT-NEED-005 · *Source:* §9 · *Priority:* mandatory · *Verify:* Test (fixtures `localhost:10.0`, `host:0`, `[::1]:0`, plus a syscall trace showing no `AF_INET`/`AF_INET6` socket) · *Status:* draft — *Rationale:* SSH-forwarded displays would otherwise open TCP connections (against TLT-SRS-074) and describe a remote machine, not this session.

## M2 — CLI surface

- [ ] TLT-SRS-040 The `telltale session get` command shall print the detection result to stdout.
  *Need:* TLT-NEED-004 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* primary data command.
- [ ] TLT-SRS-041 In JSON mode, the CLI shall emit a single `metadata` + `data` envelope that validates against the committed schema `schema/session-get.v1.json`.
  *Need:* TLT-NEED-004 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* stable machine contract (CLI Standard §6).
- [ ] TLT-SRS-042 In human mode, the `session get` command shall print one `field: value` pair per line.
  *Need:* TLT-NEED-006 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* POSIX-parseable and screen-reader-linear (§18.2.2).
- [ ] TLT-SRS-043 The CLI shall select its output mode by the CLI Standard §5 cascade, treating `AI_AGENT` or `AGENT` set to any non-empty value as agent mode.
  *Need:* TLT-NEED-004 · *Priority:* mandatory · *Verify:* Test (run under a descriptive `AI_AGENT` value) · *Status:* draft — *Rationale:* presence-based detection.
- [ ] TLT-SRS-044 The CLI shall accept every global flag listed in CLI Standard §3 with the defined names and behavior.
  *Source:* CLI Standard §3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* identical flags across Spacecraft CLIs.
- [ ] TLT-SRS-045 The CLI shall exit with the CLI Standard §4 codes and the tool-specific codes 6 and 7 as defined in this PRD §5.5.
  *Source:* CLI Standard §4 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* exit codes are the agent's control flow.
- [ ] TLT-SRS-046 On any non-zero exit in machine mode, the CLI shall write a JSON error object carrying `code`, `exit_code`, `message`, `hint`, `timestamp`, `command` and `docs_url` to stderr.
  *Source:* CLI Standard §1 rule 8 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* structured errors.
- [ ] TLT-SRS-047 Every error `hint` shall be a complete command that a non-privileged agent can run.
  *Source:* Agentic CLI §3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* prevents hallucination loops.
- [ ] TLT-SRS-048 The `telltale schema` command shall emit a JSON Schema Draft 2020-12 document covering every subcommand, its arguments and its exit codes.
  *Source:* CLI Standard rule 4 · *Priority:* mandatory · *Verify:* Test (schema validator) · *Status:* draft — *Rationale:* self-documenting surface.
- [ ] TLT-SRS-049 The `telltale schema --provider` option should emit the Anthropic, OpenAI, Gemini or MCP tool wrapping. (optional)
  *Source:* Agentic CLI §5 · *Priority:* optional · *Verify:* Test · *Status:* draft — *Rationale:* direct use in function-calling APIs.
- [ ] TLT-SRS-050 The `telltale describe` command shall report the resolved output profile, format, color state and interactivity.
  *Source:* CLI Standard rule 4 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* agents can confirm the detected mode.
- [ ] TLT-SRS-051 The `--version` output shall include the line `Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>` and the project URL.
  *Source:* §15, CLI Standard §3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* attribution.
- [ ] TLT-SRS-052 The `--help` output shall show at least two examples per subcommand, one of them using `--json`, and a footer with the project URL and maintainer name.
  *Source:* CLI Standard §3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* discoverability.
- [ ] TLT-SRS-053 Under `--verbose`, the CLI shall report the resolved theme, its deciding source, the accessible-mode state and its deciding source on stderr.
  *Source:* §11.6, §18.1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* resolution is observable.
- [ ] TLT-SRS-054 The CLI shall reject any argument containing a byte in 0x00–0x08, 0x0B–0x0C or 0x0E–0x1F with exit code 2.
  *Source:* Agentic CLI §7 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* hostile or hallucinated input defense.
- [ ] TLT-SRS-055 When stdout is not a TTY, the CLI shall emit compact JSON with null-valued fields omitted.
  *Source:* Agentic CLI §8 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* token economy.
- [ ] TLT-SRS-056 Every timestamp in CLI output shall use the ISO 8601 UTC form `YYYY-MM-DDTHH:MM:SSZ`.
  *Source:* §14, CLI Standard §1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* unambiguous time.
- [ ] TLT-SRS-057 The `session get` command shall restrict its `data` object to the fields named by `--fields`.
  *Source:* Agentic CLI §6 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* payload trimming.
- [ ] TLT-SRS-058 The CI pipeline shall run `telltale session get --json` under POSIX sh, Bash and Nushell, and fail unless each shell parses the output into the same record.
  *Source:* §7, CLI Standard shell compatibility (Nushell `from json`) · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* the JSON contract holds in every first-class shell, Nushell included.

## M3 — Tray indicator

- [ ] TLT-SRS-060 The `telltale tray run` command shall register a StatusNotifierItem with the session's StatusNotifierWatcher.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* one display path for every SNI host.
- [ ] TLT-SRS-061 The tray item shall show a distinct glyph shape for each of the four states.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* color is never the only carrier (§18.2.1).
- [ ] TLT-SRS-062 The tray item's title and tooltip shall name the current state in words.
  *Need:* TLT-NEED-006 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* screen readers announce text, not pixels.
- [ ] TLT-SRS-063 When `conflict` is `true`, the tray item's tooltip shall name each disagreeing source and its value.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* the user sees doubt rather than false certainty.
- [ ] TLT-SRS-064 The tray menu's first entry shall be a non-interactive label stating the current state and its deciding source.
  *Need:* TLT-NEED-001 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* the detail is reachable by keyboard through the host.
- [ ] TLT-SRS-065 The tray menu shall provide a "Re-detect" action and a "Quit" action.
  *Need:* TLT-NEED-001 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* manual refresh and clean exit.
- [ ] TLT-SRS-066 When the StatusNotifierWatcher's bus owner changes, the daemon shall re-register its item within 1 s.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* survives a bar or shell restart (§3.1).
- [ ] TLT-SRS-067 When no StatusNotifierWatcher exists at start-up, the daemon shall emit one `[WARN]` diagnostic and register when a watcher appears.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* start-up order independence.
- [ ] TLT-SRS-068 When the daemon receives `SIGHUP`, it shall re-classify the session and update the item within 100 ms.
  *Need:* TLT-NEED-001 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* scriptable refresh.
- [ ] TLT-SRS-069 When the daemon receives `SIGTERM` or `SIGINT`, it shall unregister its item and exit with code 0 within 500 ms.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* clean shutdown with no orphaned icon.
- [ ] TLT-SRS-070 When the bus name `org.spacecraftsoftware.Telltale` is already owned, `tray run` shall exit with code 5 and a hint naming the running instance.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* a single instance per session.
- [ ] TLT-SRS-071 The idle daemon shall perform at most 5 voluntary context switches over 600 s without events on the reference machine.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* zero idle CPU (budget §6).
- [ ] TLT-SRS-072 The idle daemon's peak resident memory shall not exceed 12 MiB on the reference machine.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* budget §6.
- [ ] TLT-SRS-073 Outside the optional XEmbed backend (TLT-SRS-084), the daemon shall not hold a display-server connection open after a classification completes.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* never keeps XWayland alive.
- [ ] TLT-SRS-074 The `telltale` binary shall not open any socket other than an `AF_UNIX` socket.
  *Source:* §9 · *Priority:* mandatory · *Verify:* Test (syscall trace) · *Status:* draft — *Rationale:* no network, no tracking.
- [ ] TLT-SRS-075 The `telltale` binary shall not create or modify any file.
  *Source:* §9 · *Priority:* mandatory · *Verify:* Test (syscall trace) · *Status:* draft — *Rationale:* minimal footprint; read-only configuration.
- [ ] TLT-SRS-076 The theme resolver shall resolve the palette and variant by the two-stage §11.6 precedence, with an unusable slug falling through to the next source.
  *Source:* §11.6 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* system-theme contract.
- [ ] TLT-SRS-077 The icon renderer shall render all four state icons for every theme in the §11.6.1 registered set.
  *Source:* §11.6.1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* any registered theme works.
- [ ] TLT-SRS-078 Each colored state glyph shall measure at least 3:1 contrast against its tile fill for every registered theme.
  *Source:* §11, WCAG 1.4.11 · *Priority:* mandatory · *Verify:* Analysis (computed from `steelbore.toml`) · *Status:* draft — *Rationale:* non-text contrast regardless of panel color.
- [ ] TLT-SRS-079 The source tree shall contain no color hex literal outside the vendored `steelbore.toml`.
  *Source:* §11.4 · *Priority:* mandatory · *Verify:* Inspection (CI grep) · *Status:* draft — *Rationale:* values are read, never retyped.
- [ ] TLT-SRS-080 The tray item shall offer `color`, `symbolic` and `mono` icon styles, selectable by `--icon-style` and configuration.
  *Need:* TLT-NEED-007 · *Priority:* expected · *Verify:* Test · *Status:* draft — *Rationale:* fits hosts that recolor symbolic icons.
- [ ] TLT-SRS-081 When accessible mode is active by the §18.1 precedence, the tray item shall use the resolved palette's `-high-contrast` sibling.
  *Need:* TLT-NEED-006 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* §18 accessible mode.
- [ ] TLT-SRS-082 The tray item shall set the SNI `IconAccessibleDesc` property to the current state in words.
  *Need:* TLT-NEED-006 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* hosts that read it (Plasma) give Orca a description of the icon itself, not only the tooltip.
- [ ] TLT-SRS-083 The `tray run` command shall request its bus name with replacement allowed and, when it loses the name, unregister its item and exit with code 0.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* a native frontend takes over without two icons showing side by side.
- [ ] TLT-SRS-084 When the classified state is `x11` and `--backend xembed` is given, `tray run` shall dock the state icon into the tray that owns the `_NET_SYSTEM_TRAY_S<n>` selection for its screen, with the state in words as the window title. (optional)
  *Need:* TLT-NEED-003 · *Priority:* optional · *Verify:* Test (Xvfb with a test tray selection owner) · *Status:* draft — *Rationale:* a real icon in Polybar's `internal/tray` and other XEmbed trays on LeftWM (decision D-8).
- [ ] TLT-SRS-085 When `--backend xembed` is given and the classified state is not `x11`, `tray run` shall exit with code 2 and a hint naming `--backend sni`. (optional)
  *Need:* TLT-NEED-005 · *Priority:* optional · *Verify:* Test · *Status:* draft — *Rationale:* an X connection held under Wayland would keep XWayland alive (K-7).

## M4 — Bar module

- [ ] TLT-SRS-090 The `bar watch --style waybar` command shall print one JSON object per line carrying `text`, `alt`, `tooltip` and `class` fields.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* native Waybar custom-module protocol (Niri, Margo).
- [ ] TLT-SRS-091 The `bar watch --style polybar` command shall print one text line per state with Polybar color tags taken from the resolved theme.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* LeftWM's common bar lacks SNI support.
- [ ] TLT-SRS-092 The `bar watch --style plain` command shall print the state slug alone on each line.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* works with any script-driven bar.
- [ ] TLT-SRS-093 The `bar watch` command shall print a line at start-up and after each re-classification, and at no other time.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* event-driven, no polling.
- [ ] TLT-SRS-094 When `NO_COLOR` is set, the `polybar` style shall emit no color tags.
  *Source:* §18.2.1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* honors `NO_COLOR`.
- [ ] TLT-SRS-095 When stdout is closed by the reader, `bar watch` shall exit with code 0 without panicking.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* bar reloads are routine.
- [ ] TLT-SRS-096 The manual shall document working bar configurations for Waybar, ironbar and Polybar.
  *Need:* TLT-NEED-003 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* setup without guesswork.

## M5 — Packaging, docs and v0.1 release

- [ ] TLT-SRS-100 The repository shall provide `packaging/guix.scm`, `packaging/default.nix` and `packaging/PKGBUILD`, each carrying the release version and its SHA-256 checksum.
  *Source:* §5.5 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* distribution on Guix, Nix and Arch.
- [ ] TLT-SRS-101 Before a release tag is pushed, the release shall be installed from each of the three package definitions into a clean environment, run once and uninstalled.
  *Source:* §25.3 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* a package that builds is not a package that installs.
- [ ] TLT-SRS-102 The manual `doc/telltale.texi` shall build to `.info`, `.html` and `.pdf`.
  *Source:* §8 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* canonical reference.
- [ ] TLT-SRS-103 Each package definition shall run `install-info` for the Telltale manual.
  *Source:* §8 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* the manual is reachable through `info telltale`.
- [ ] TLT-SRS-104 The manual shall contain `Needs`, `Requirements` and `Interfaces` nodes.
  *Source:* §20.1, §23.2 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* the requirements and ICD ship with the docs.
- [ ] TLT-SRS-105 The packages shall install an XDG autostart entry that starts `telltale tray run`.
  *Need:* TLT-NEED-003 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* portable autostart without systemd.
- [ ] TLT-SRS-106 The packages shall install the state icons into the `hicolor` icon theme.
  *Need:* TLT-NEED-003 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* hosts that prefer `IconName`.
- [ ] TLT-SRS-107 Each release shall ship a CycloneDX SBOM generated from the locked inputs in the release CI run.
  *Source:* §24.3 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* Category C SBOM obligation.
- [ ] TLT-SRS-108 The stripped release binary shall not exceed 4.0 MiB.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* budget §6.
- [ ] TLT-SRS-109 The command `telltale session get --json` shall complete within 25 ms median cold start on the reference machine.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test (hyperfine) · *Status:* draft — *Rationale:* budget §6.
- [ ] TLT-SRS-110 The v0.1 release manifest shall record a validation note for each of Niri, Margo, LeftWM, COSMIC, GNOME and KDE Plasma, with KDE Plasma covered in both its Wayland and X11 sessions.
  *Source:* §21.5, §25.3 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* validation against needs in the real environment.
- [ ] TLT-SRS-111 The release validation shall confirm with Orca that the tray item's state is announced on GNOME and on KDE Plasma.
  *Source:* §18.4 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* accessibility claims are exercised, not inspected.
- [ ] TLT-SRS-112 Each release shall be cut from a signed tag.
  *Source:* §6.3, §19.4 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* verifiable provenance.
- [ ] TLT-SRS-113 The packages shall install a `systemd --user` unit for `telltale tray run`, bound to `graphical-session.target` and not enabled by default.
  *Need:* TLT-NEED-003 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* restart-on-failure for systemd users; the XDG autostart entry stays the portable default.

## M6 — Native COSMIC applet

- [ ] TLT-SRS-120 The `telltale-cosmic` applet shall display the current state icon in the COSMIC panel.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* native COSMIC integration.
- [ ] TLT-SRS-121 The applet shall report the same state as `telltale session get` for the same session.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* one classifier, one answer.
- [ ] TLT-SRS-122 The applet's popup shall state the current state, its deciding source and any conflict in words.
  *Need:* TLT-NEED-006 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* detail without a terminal.
- [ ] TLT-SRS-123 The applet's panel button shall expose an accessible name and role that Orca announces.
  *Source:* §18.3 · *Priority:* mandatory · *Verify:* Test (Orca) · *Status:* draft — *Rationale:* AccessKit bridge through libcosmic.
- [ ] TLT-SRS-124 The applet shall draw its state icon from the resolved Steelbore theme.
  *Source:* §11, §13 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* palette binding is unconditional.
- [ ] TLT-SRS-125 Each of the three package definitions shall build and install the applet.
  *Source:* §5.5 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* distribution parity.
- [ ] TLT-SRS-126 The manual shall document disabling the tray autostart where the native applet is used.
  *Need:* TLT-NEED-007 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* avoids two indicators side by side.
- [ ] TLT-SRS-127 While running, the applet shall own the bus name `org.spacecraftsoftware.Telltale`, replacing any `tray run` instance that holds it.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* the native applet wins over the tray icon without autostart tricks (with TLT-SRS-083).

## M7 — Native GNOME extension

- [ ] TLT-SRS-130 The GNOME Shell extension shall be authored in TypeScript, with `strict`, `noUncheckedIndexedAccess`, `noImplicitOverride` and `exactOptionalPropertyTypes` enabled.
  *Source:* §3.1.1 · *Priority:* mandatory · *Verify:* Inspection · *Status:* draft — *Rationale:* type safety is the stability lever on GJS.
- [ ] TLT-SRS-131 The CI pipeline shall fail when `tsc --noEmit` reports an error in the extension, or when the extension source contains `any`, a non-null assertion or `@ts-ignore`.
  *Source:* §3.1.1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* typecheck gate, not just transpile.
- [ ] TLT-SRS-132 The extension shall display the current state icon in the GNOME Shell top bar.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* native GNOME integration without AppIndicator.
- [ ] TLT-SRS-133 The extension shall validate the `session get` JSON payload at run time before using any field.
  *Source:* §3.1.1 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* boundary data is `unknown` until parsed.
- [ ] TLT-SRS-134 When the `telltale` binary is missing or returns invalid data, the extension shall classify the session from the Shell's own compositor state and the existence of the `DISPLAY` socket, set `decided_by` to `shell`, and name the cause in the tooltip.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* an extension installed from extensions.gnome.org without the binary still works; it never connects to X, so it cannot start XWayland (TLT-SRS-026).
- [ ] TLT-SRS-135 The extension shall support GNOME Shell 50 and 51.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* current stable Shell releases at v0.2 planning.
- [ ] TLT-SRS-136 The extension's panel button shall expose an accessible name that Orca announces.
  *Source:* §18.3 · *Priority:* mandatory · *Verify:* Test (Orca) · *Status:* draft — *Rationale:* screen-reader access.
- [ ] TLT-SRS-137 The extension bundle shall contain non-minified JavaScript output that meets the extensions.gnome.org review guidelines.
  *Need:* TLT-NEED-007 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* publishable on extensions.gnome.org.
- [ ] TLT-SRS-138 While enabled, the extension shall own the bus name `org.spacecraftsoftware.Telltale`, replacing any `tray run` instance that holds it.
  *Need:* TLT-NEED-007 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* no second icon through AppIndicator (with TLT-SRS-083); the same name later carries the v0.3 window interface (TLT-SRS-143).

## M8 — Focused-window indicator

- [ ] TLT-SRS-140 The `telltale window get` command shall report the focused window's client type as `wayland`, `xwayland` or `unknown`.
  *Need:* TLT-NEED-008 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* per-window visibility.
- [ ] TLT-SRS-141 When no backend can determine the client type with certainty, `window get` shall report `unknown` with a machine-readable reason.
  *Need:* TLT-NEED-008 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* never guess.
- [ ] TLT-SRS-142 On KDE Plasma, `window get` shall determine the focused window's client type through KWin.
  *Need:* TLT-NEED-008 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* Plasma exposes the information.
- [ ] TLT-SRS-143 On GNOME, the extension shall export the focused window's client type over the session bus for `window get` to read.
  *Need:* TLT-NEED-008 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* only the Shell can see `Meta.Window`.
- [ ] TLT-SRS-144 When a focused-window backend is available, the tray item shall show the focused window's client type as a badge distinct from the session glyph.
  *Need:* TLT-NEED-008 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* at-a-glance per-window state.
- [ ] TLT-SRS-145 Focused-window tracking shall add no periodic wakeups, taking updates only from compositor events.
  *Need:* TLT-NEED-005 · *Priority:* mandatory · *Verify:* Test · *Status:* draft — *Rationale:* preserves the idle budget.
- [ ] TLT-SRS-146 The project shall record a feasibility finding for a Niri backend that compares the focused-window PID against `xwayland-satellite`.
  *Need:* TLT-NEED-008 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* spike before commitment.
- [ ] TLT-SRS-147 The project shall record a feasibility finding for a COSMIC backend.
  *Need:* TLT-NEED-008 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* spike before commitment.
- [ ] TLT-SRS-148 The project shall record a feasibility finding for a Margo backend using its IPC socket.
  *Need:* TLT-NEED-008 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* spike before commitment.
- [ ] TLT-SRS-149 The project shall record a feasibility finding for a compositor-independent XWayland-side focus heuristic that does not start on-demand XWayland.
  *Need:* TLT-NEED-008 · *Priority:* expected · *Verify:* Inspection · *Status:* draft — *Rationale:* a possible generic fallback.

---

*Telltale is Spacecraft Software, maintained by Mohamed Hammad
<Mohamed.Hammad@SpacecraftSoftware.org> — <https://Telltale.SpacecraftSoftware.org/>.*
