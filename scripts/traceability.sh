#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# TLT-SRS-013: generates the requirement traceability matrix and fails when a
# verified requirement has no evidence, or when evidence cites an unknown
# identifier (Standard §21.3). Requirements come from the manual's baselined
# copy, doc/requirements.texi; evidence is every tracked file that names an
# identifier, plus doc/evidence.txt. POSIX sh; run from the repository root.
#
# Usage: sh scripts/traceability.sh [--release] > matrix.tsv
#   --release  also fail on open required requirements of the MVP
#              milestones, M0-M5 (the v0.1 release gate)

set -eu

release=0
[ "${1:-}" = "--release" ] && release=1

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# id <tab> verified|open <tab> required|optional <tab> milestone
awk '/^@subheading M[0-9]+ / { m = $2 }
     /^@item @anchor\{TLT-SRS-/ { id = $0; sub(/.*\}/, "", id); sub(/ .*/, "", id); opt = ($0 ~ /\(optional\)/) }
     /^Tracking: / { printf "%s\t%s\t%s\t%s\n", id, ($0 ~ /verified/ ? "verified" : "open"), (opt ? "optional" : "required"), m }' \
    doc/requirements.texi | sort > "$work/reqs"

# id <tab> file:line, from tracked files other than the baselined copy.
git grep -n -o -E 'TLT-SRS-[0-9]{3}' -- . ':(exclude)doc/requirements.texi' ':(exclude)doc/evidence.txt' |
    awk -F: '{ printf "%s\t%s:%s\n", $3, $1, $2 }' | sort > "$work/markers"

status=0

# Inspection and measurement evidence.
grep -v '^#' doc/evidence.txt | grep -v '^$' | while read -r id kind rest; do
    case $kind in
        file)
            for path in $rest; do
                [ -e "$path" ] || { echo "[ERROR] $id: evidence file $path missing" >&2; echo fail; }
            done ;;
        grep)
            path=${rest%% *}; text=${rest#* }
            grep -q -F "$text" "$path" || { echo "[ERROR] $id: $path lacks \"$text\"" >&2; echo fail; }
            ;;
        measured) ;;
        *) echo "[ERROR] $id: unknown evidence kind $kind" >&2; echo fail ;;
    esac
    printf '%s\t%s:%s\n' "$id" "doc/evidence.txt" "$kind" >> "$work/markers"
done > "$work/evidence-failures"
[ -s "$work/evidence-failures" ] && status=1
sort -o "$work/markers" "$work/markers"

# Markers citing identifiers that do not exist.
cut -f1 "$work/reqs" > "$work/ids"
cut -f1 "$work/markers" | sort -u | while read -r id; do
    grep -qx "$id" "$work/ids" || { echo "[ERROR] unknown requirement $id cited at $(grep "^$id	" "$work/markers" | cut -f2 | head -1)" >&2; echo fail; }
done > "$work/unknown"
[ -s "$work/unknown" ] && status=1

# The matrix, and the checks on it.
printf 'requirement\tmilestone\tpriority\ttracking\tevidence\n'
while IFS='	' read -r id tracking priority milestone; do
    evidence=$(grep "^$id	" "$work/markers" | cut -f2 | tr '\n' ' ' | sed 's/ $//')
    printf '%s\t%s\t%s\t%s\t%s\n' "$id" "$milestone" "$priority" "$tracking" "${evidence:--}"
    if [ "$tracking" = verified ] && [ -z "$evidence" ]; then
        echo "[ERROR] $id is verified but no evidence cites it" >&2
        echo fail >> "$work/gaps"
    fi
    case $milestone in M[0-5]) in_mvp=1 ;; *) in_mvp=0 ;; esac
    if [ "$release" = 1 ] && [ "$in_mvp" = 1 ] && [ "$priority" = required ] && [ "$tracking" = open ]; then
        echo "[ERROR] $id is required and still open" >&2
        echo fail >> "$work/gaps"
    fi
done < "$work/reqs"
[ -s "$work/gaps" ] 2>/dev/null && status=1

verified=$(grep -c '	verified	' "$work/reqs" || true)
total=$(wc -l < "$work/reqs")
echo "[INFO] $verified of $total requirements verified" >&2
exit "$status"
