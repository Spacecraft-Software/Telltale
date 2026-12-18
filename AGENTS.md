# AGENTS.md — Telltale

Context for coding agents working in this repository. Keep it current; it is
the single source of project knowledge for agents, Claude Code included;
there is no `CLAUDE.md`.

## What this is

Telltale shows which display protocol the current graphical session runs on:
`wayland`, `wayland_xwayland`, `x11` or `unknown`. It is a Spacecraft Software
project under The Steelbore Standard v2.14, **assurance category C**.

- **Requirements:** the PRD, section 12. It is kept out of this repository:
  the tracked copy lives in the Docs repo ([`telltale/prd/PRD.md`](https://github.com/Spacecraft-Software/Docs/blob/main/telltale/prd/PRD.md));
  a working copy may sit at `./PRD.md`, which is gitignored along with
  `PLAN.md` and `TODO.md`. Never commit them here. Every requirement has a
  permanent `TLT-SRS-NNN` identifier; cite it in tests (`// TLT-SRS-020`) and
  commit messages. Never renumber or reuse an identifier.
- **Milestones:** M0 foundation, M1 detection core, M2 CLI, M3 tray, M4 bar
  module, M5 packaging and v0.1 release (MVP = M0–M5), M6 COSMIC applet,
  M7 GNOME extension, M8 focused-window indicator.

## Layout

| Path | Contents |
|------|----------|
| `crates/telltale-core` | Probes, the pure classifier, corroboration, desktop slug. All I/O goes through the `Probes` trait. |
| `crates/telltale-core/tests` | Detection tests against fake probes. |
| `crates/telltale-theme` | Steelbore theme resolution (§11.6, pure function) and state-icon rendering (`tiny-skia`). `assets/steelbore.toml` is vendored verbatim from the `steelbore-color-palette` skill; `build.rs` compiles it. Never edit the TOML by hand; re-copy it. |
| `crates/telltale` | The binary: `session get`, `tray run`, `bar watch`, `schema`, `describe`. `schema.rs` is the single source of the JSON contract; `tray.rs` is the SNI daemon (`ksni`); `bar.rs` is the status-bar line protocol. |
| `crates/telltale/tests` | End-to-end CLI tests, syscall traces (need `strace`; set `STRACE=` to a path if it is not on `PATH`), and tray tests on a private `dbus-daemon` with a mock StatusNotifierWatcher. `TELLTALE_REQUIRE_TOOLS=1` turns a missing-tool skip into a failure (CI sets it). |
| `schema/session-get.v1.json` | Committed contract, generated from `schema.rs`; refresh with `TELLTALE_BLESS=1 cargo test -p telltale committed_schema`. |
| `data/` | XDG autostart entry (`telltale-tray.desktop`) and systemd user unit template (`telltale-tray.service.in`, `@BINDIR@` substituted at install). |
| `scripts/` | POSIX `sh` helpers: CI checks (`check-text.sh`, `check-colors.sh`, `cross-shell.sh`) and `install-data.sh`, which every package definition uses to install icons, autostart entry, unit, manual and docs. |

Build-time tools: `cargo run --release -p telltale-theme --example export_hicolor -- <dir>`
writes the hicolor icon tree for packaging (the `telltale` binary itself never
writes files); `cargo bench -p telltale-core --bench detect` measures
TLT-SRS-033.

| `doc/telltale.texi` | The manual (Texinfo, CC-BY-SA-4.0). `doc/requirements.texi` is generated from the PRD by `scripts/gen-requirements.sh` — regenerate it after ticking the PRD, never edit it. `doc/evidence.txt` records inspection and measurement evidence for `scripts/traceability.sh`; `doc/validation.txt` holds the per-desktop release checklist and its records, appended by `scripts/validate-desktop.sh <target>` (TLT-SRS-110, 111). Build with `sh scripts/build-manual.sh info html pdf` (zero warnings required). |

| `packaging/` | `guix.scm`, `default.nix`, `PKGBUILD` (+ `telltale.install`). All build the release tarball by hash; `scripts/release-tarball.sh <version> [ref] --apply` writes the hashes. After any `Cargo.lock` change run `python3 -I scripts/guix-crates.py` (CI-equivalent check: `--check`). |
| `flake.nix` | Builds the working tree (`nix build`) and provides a dev shell (`nix develop`). |
| `.github/workflows/` | `ci.yml` (every push), `packages.yml` (clean install from each package definition, TLT-SRS-101; run before every tag), `release.yml` (on a `v*` tag: release gate, tarball, SBOM, draft release). |

Planned: `crates/telltale-cosmic`, `gnome-extension/`.

## Commands

```nushell
cargo fmt --all; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo test --workspace --locked
cargo run -p telltale -- session get --json
sh scripts/cross-shell.sh target/debug/telltale
sh scripts/build-manual.sh info html; sh scripts/traceability.sh > /dev/null
```

Order matters: `cargo fmt` before `cargo clippy`, because formatting can
change what clippy sees.

## Invariants — never break these

1. **Never connect to an X server while a Wayland socket is reachable**
   (TLT-SRS-026). On-demand XWayland would start just because we looked.
2. **Never contact a remote `DISPLAY`.** Only `:N`, `:N.S`, `unix:N`,
   `unix:N.S` are local (TLT-SRS-035). The binary opens `AF_UNIX` sockets
   only (TLT-SRS-074).
3. **Probes decide; claims only corroborate.** logind and
   `XDG_SESSION_TYPE` can set `conflict`, never the state (TLT-SRS-029).
4. **Detection never fails or panics.** A failing source is recorded as
   unavailable with its error text (TLT-SRS-031, TLT-SRS-032).
5. **No display-server connection is held** after classification
   (TLT-SRS-073), except by the optional XEmbed backend in the `x11` state.

## Code rules

- Rust, edition 2024. Load the Microsoft Pragmatic Rust Guidelines before
  editing any `.rs` file. `unsafe` is forbidden; `unwrap`/`expect` are denied
  outside tests (a proven invariant may use a reasoned `#[expect]`).
- Every source file starts with the two-line SPDX header; other files are
  covered by `REUSE.toml`.
- Colors: never write a hex literal; values come from the vendored
  `steelbore.toml` (TLT-SRS-079).
- Timestamps: UTC ISO 8601 with `Z`, via `jiff` (TLT-SRS-056).
- No network access, no telemetry, no file writes (TLT-SRS-074, TLT-SRS-075).
- Shell snippets in docs and CI are POSIX `sh` or Nushell; no Bashisms.

## Progress reporting

Report progress as the Standard §17.1 block read off the PRD: one row per
milestone `M0`–`M8`, then `MVP` (Telltale v0.1) and `PRD`. A requirement
counts as done only when its checkbox is ticked, which happens when it is
verified.
