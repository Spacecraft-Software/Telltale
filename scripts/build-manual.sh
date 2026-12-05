#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the manual (TLT-SRS-102): doc/telltale.info always, plus HTML and
# A4 PDF when asked. Any makeinfo warning fails the build: a manual is done
# only at zero errors and zero warnings. POSIX sh; run from the source root.
#
# Usage: sh scripts/build-manual.sh [info] [html] [pdf]   (default: info)

set -eu

formats=${*:-info}
log=$(mktemp)
trap 'rm -f "$log"' EXIT

strict() { # command...
    if ! "$@" 2>"$log"; then cat "$log" >&2; exit 1; fi
    # Build sandboxes (Nix, Guix) have no locales; makeinfo then says so
    # once. That is about the build host, not the document.
    grep -v -x 'Cannot find a locale compatible with document strings translations' "$log" > "$log.kept" || true
    mv "$log.kept" "$log"
    if [ -s "$log" ]; then
        echo "[ERROR] $1 printed warnings:" >&2
        cat "$log" >&2
        exit 1
    fi
}

cd doc
for format in $formats; do
    case $format in
        info) strict makeinfo --no-split --output=telltale.info telltale.texi ;;
        html) strict texi2any --html --no-split --css-include=spacecraft.css --output=telltale.html telltale.texi ;;
        pdf) texi2pdf --texinfo=@afourpaper --batch --quiet --clean --output=telltale.pdf telltale.texi ;;
        *) echo "[ERROR] unknown format $format (info, html, pdf)" >&2; exit 2 ;;
    esac
    echo "[OK] doc/telltale.$format"
done
