#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# TLT-SRS-006: fail when a tracked text file contains a CR byte or a UTF-8
# BOM, or lacks a final newline (Standard §6.5). POSIX sh; run from the
# repository root.

set -eu

status=0
cr=$(printf '\r')
bom=$(printf '\357\273\277')

# `git grep -I` skips binary files.
if git grep -I -l -e "$cr" -- . >/dev/null 2>&1; then
    echo "[ERROR] CR bytes in:" >&2
    git grep -I -l -e "$cr" -- . >&2
    status=1
fi

if git grep -I -l -e "$bom" -- . >/dev/null 2>&1; then
    echo "[ERROR] UTF-8 BOM in:" >&2
    git grep -I -l -e "$bom" -- . >&2
    status=1
fi

# Every non-empty tracked text file ends with a newline byte.
git grep -I -l -e '' -- . | while IFS= read -r file; do
    if [ -s "$file" ] && [ "$(tail -c 1 "$file" | od -A n -t x1 | tr -d ' \n')" != "0a" ]; then
        echo "[ERROR] no final newline: $file" >&2
        echo missing
    fi
done | grep -q missing && status=1

exit "$status"
