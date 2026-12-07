#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# TLT-SRS-110, TLT-SRS-111: release validation on one target desktop. Run it
# inside the target session, with the indicator running (autostart, the
# systemd user unit, or `telltale tray run &`). It checks what a script can,
# asks about what only a person can see or hear, and appends one record to
# doc/validation.txt. The steps are listed in that file's header.
#
# Usage: sh scripts/validate-desktop.sh <target> [telltale binary]
#   target: niri margo leftwm cosmic gnome kde-wayland kde-x11

set -eu

target=${1:-}
bin=${2:-telltale}
record=doc/validation.txt

case $target in
    niri | margo) expect="wayland wayland_xwayland" ;;
    cosmic | gnome | kde-wayland) expect="wayland_xwayland" ;;
    leftwm | kde-x11) expect="x11" ;;
    *)
        echo "[ERROR] unknown target '${target}'" >&2
        echo "[HINT] one of: niri margo leftwm cosmic gnome kde-wayland kde-x11" >&2
        exit 2 ;;
esac
case $target in
    gnome | kde-wayland | kde-x11) orca_target=1 ;;
    *) orca_target=0 ;;
esac

[ -f "$record" ] || { echo "[ERROR] run from the repository root ($record not found)" >&2; exit 2; }
command -v "$bin" > /dev/null 2>&1 || { echo "[ERROR] $bin not found" >&2; echo "[HINT] pass the binary: sh $0 $target target/release/telltale" >&2; exit 2; }

failed=0
check() { # <label> <0|1>
    if [ "$2" = 1 ]; then echo "[OK]   $1"; else echo "[FAIL] $1"; failed=1; fi
}
ask() { # <question>; prints y or n
    while :; do
        printf '%s [y/n] ' "$1" > /dev/tty
        read -r answer < /dev/tty
        case $answer in
            y | Y | yes) echo y; return ;;
            n | N | no) echo n; return ;;
        esac
    done
}

# Automatic checks.
row=$("$bin" session get --format csv --fields state,decided_by,conflict,desktop | sed -n 2p)
state=${row%%,*}
rest=${row#*,}; decided=${rest%%,*}
rest=${rest#*,}; conflict=${rest%%,*}
desktop=${rest#*,}
echo "[INFO] state=$state decided_by=$decided conflict=$conflict desktop=$desktop"

ok=0
for s in $expect; do [ "$state" = "$s" ] && ok=1; done
check "state is one of: $expect" "$ok"
check "no conflict between probes and the session's claims" "$([ "$conflict" = false ] && echo 1 || echo 0)"

tray=n
if command -v busctl > /dev/null 2>&1; then
    pid=$(busctl --user status org.spacecraftsoftware.Telltale 2> /dev/null | sed -n 's/^PID=//p')
    if [ -n "$pid" ]; then
        items=$(busctl --user get-property org.kde.StatusNotifierWatcher /StatusNotifierWatcher \
            org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems 2> /dev/null || true)
        case $items in *"-$pid-"*) tray=y ;; esac
        check "indicator (PID $pid) registered with the tray host" "$([ "$tray" = y ] && echo 1 || echo 0)"
    else
        check "indicator running (org.spacecraftsoftware.Telltale owned)" 0
    fi
else
    echo "[WARN] busctl not found; tray registration not checked"
fi

# What only a person can confirm.
icon=$(ask "Is the Telltale icon in the tray, with the glyph for '$state'?")
tooltip=$(ask "Does hovering it show the state, 'Decided by …' and 'Desktop: $desktop'?")
menu=$(ask "Does the menu show the state line, and do Re-detect and Quit work?")
for a in "$icon" "$tooltip" "$menu"; do [ "$a" = y ] || failed=1; done
orca=-
if [ "$orca_target" = 1 ]; then
    orca=$(ask "With Orca on, does focusing the tray icon speak the state in words?")
    [ "$orca" = y ] || failed=1
fi
printf 'Note (optional, one line): ' > /dev/tty
read -r note < /dev/tty

result=pass
[ "$failed" = 0 ] || result=fail
commit=$(git rev-parse --short HEAD 2> /dev/null || echo unknown)
version=$("$bin" --version --json | sed -n 's/.*"data":{"tool":"telltale","version":"\([^"]*\)".*/\1/p')
line="$target $(date -u +%Y-%m-%d) $version $commit state=$state conflict=$conflict tray=$tray icon=$icon tooltip=$tooltip menu=$menu orca=$orca $result${note:+ $note}"
echo "$line" >> "$record"
echo "[INFO] recorded in $record:"
echo "$line"
[ "$result" = pass ]
