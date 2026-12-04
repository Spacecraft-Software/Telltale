#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# TLT-SRS-058: `telltale session get --json` parses into the same record in
# POSIX sh, Bash and Nushell. Each shell runs the binary itself and extracts
# the `data` object; the three results must be identical.
#
# Usage: sh scripts/cross-shell.sh [path/to/telltale]
# Needs: jq, bash, nu.

set -eu

bin=${1:-target/debug/telltale}
case $bin in
    /*) ;;
    *) bin=$(pwd)/$bin ;;
esac

# Every shell sees the same fixed environment, so the detection is identical.
fixed_env='env -i DISPLAY=localhost:10.0 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP=LeftWM'

from_sh=$(sh -c "$fixed_env '$bin' session get --json" | jq -S -c '.data')
from_bash=$(bash -c "$fixed_env '$bin' session get --json" | jq -S -c '.data')
from_nu=$(nu --no-config-file -c "^env -i DISPLAY=localhost:10.0 XDG_SESSION_TYPE=x11 XDG_CURRENT_DESKTOP=LeftWM '$bin' session get --json | from json | get data | to json --raw" | jq -S -c '.')

status=0
for pair in "bash:$from_bash" "nu:$from_nu"; do
    shell=${pair%%:*}
    value=${pair#*:}
    if [ "$value" != "$from_sh" ]; then
        echo "[ERROR] $shell record differs from POSIX sh" >&2
        echo "  sh:     $from_sh" >&2
        echo "  $shell: $value" >&2
        status=1
    fi
done

if [ "$status" -eq 0 ]; then
    echo "[OK] sh, bash and nu parse the same record: $from_sh"
fi
exit "$status"
