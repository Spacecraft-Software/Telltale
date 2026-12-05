#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Installs everything Telltale ships besides the binary: the XDG autostart
# entry (TLT-SRS-105), hicolor icons (TLT-SRS-106), the systemd user unit
# (TLT-SRS-113), the Info manual when built, and docs. Shared by
# packaging/guix.scm, packaging/default.nix and packaging/PKGBUILD so the
# three install the same files. POSIX sh; run from the source root.
#
# Usage: sh scripts/install-data.sh <hicolor-tree>
# Environment:
#   DESTDIR     staging root (default: empty)
#   PREFIX      installation prefix (default: /usr/local)
#   BINDIR      where the binary lives, for the unit (default: $PREFIX/bin)
#   SYSCONFDIR  configuration root (default: /etc when PREFIX=/usr,
#               else $PREFIX/etc)

set -eu

icons=${1:?usage: install-data.sh <hicolor-tree>}
destdir=${DESTDIR:-}
prefix=${PREFIX:-/usr/local}
bindir=${BINDIR:-$prefix/bin}
if [ -z "${SYSCONFDIR:-}" ]; then
    if [ "$prefix" = /usr ]; then SYSCONFDIR=/etc; else SYSCONFDIR=$prefix/etc; fi
fi
datadir=$prefix/share

install_file() { # mode source destination
    mkdir -p "$(dirname "$destdir$3")"
    cp "$2" "$destdir$3"
    chmod "$1" "$destdir$3"
}

# Autostart entry: starts `telltale tray run` in every XDG session.
install_file 0644 data/telltale-tray.desktop "$SYSCONFDIR/xdg/autostart/telltale-tray.desktop"

# systemd user unit, shipped disabled: enable it instead of autostart if
# restart-on-failure is wanted.
mkdir -p "$destdir$prefix/lib/systemd/user"
sed "s|@BINDIR@|$bindir|g" data/telltale-tray.service.in > "$destdir$prefix/lib/systemd/user/telltale-tray.service"
chmod 0644 "$destdir$prefix/lib/systemd/user/telltale-tray.service"

# Icons: <size>x<size>/{status,apps}/*.png from the exporter.
(cd "$icons" && find . -type f -name '*.png') | while IFS= read -r icon; do
    install_file 0644 "$icons/$icon" "$datadir/icons/hicolor/${icon#./}"
done

# Info manual, if built (doc/telltale.info).
if [ -f doc/telltale.info ]; then
    install_file 0644 doc/telltale.info "$datadir/info/telltale.info"
fi

# Documentation and licence.
for f in README.md CHANGELOG.md CREDITS.md NOTICE SKILL.md; do
    install_file 0644 "$f" "$datadir/doc/telltale/$f"
done
install_file 0644 LICENSE "$datadir/licenses/telltale/LICENSE"

echo "[OK] installed Telltale data under $destdir$prefix"
