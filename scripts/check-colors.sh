#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# TLT-SRS-079: no colour hex literal in the source tree outside the vendored
# palette contract (Standard §11.4: values are read, never retyped). POSIX
# sh; run from the repository root.

set -eu

palette=crates/telltale-theme/assets/steelbore.toml
# The manual's HTML theme, vendored verbatim from the
# spacecraft-texinfo-document skill (itself generated from the palette).
css=doc/spacecraft.css

if git grep -n -I -E '#[0-9A-Fa-f]{6}([^0-9A-Za-z]|$)' -- . ":(exclude)$palette" ":(exclude)$css"; then
    echo "[ERROR] colour hex literals found outside $palette and $css" >&2
    exit 1
fi
echo "[OK] no colour hex literals outside $palette and $css"
