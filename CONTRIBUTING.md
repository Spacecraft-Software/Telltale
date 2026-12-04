# Contributing to Telltale

Contributions are welcome, but whether and when a change is merged is at the
maintainer's discretion. Open an issue before large changes.

- **Scope.** Session detection, the tray indicator, bar modules, the CLI and
  the native COSMIC and GNOME frontends. Requirements live in
  [`PRD.md`](PRD.md); cite the `TLT-SRS-NNN` identifier a change serves.
- **Code.** Rust, following the Microsoft Pragmatic Rust Guidelines and the
  Steelbore Standard. No `unsafe` (forbidden workspace-wide), and no
  `unwrap` or `expect` outside tests. Before a pull request, run:

  ```nushell
  cargo fmt --all; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo test --workspace --locked
  ```

<!-- REUSE-IgnoreStart -->
- **Headers.** Every new source file starts with the two-line SPDX header
  (`SPDX-FileCopyrightText` and `SPDX-License-Identifier: GPL-3.0-or-later`).
<!-- REUSE-IgnoreEnd -->
- **Text files.** LF line endings, UTF-8 without BOM, a final newline.
- **Sign-off.** Add `Signed-off-by:` to each commit (Developer Certificate of
  Origin), and sign commits cryptographically.
- **License.** Contributions are accepted under GPL-3.0-or-later.
- **Security issues** go through [`SECURITY.md`](SECURITY.md), never a public
  issue.
