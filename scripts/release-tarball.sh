#!/bin/sh
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the release tarball dist/telltale-<version>.tar.gz from a git ref
# and, with --apply, writes its SHA-256 into the three package definitions
# (TLT-SRS-100). The definitions are export-ignored, so recording the hash
# never changes the tarball. POSIX sh; needs git, gzip, sha256sum and nix
# (for the SRI and nix-base32 forms). Run from the repository root.
#
# Usage: sh scripts/release-tarball.sh <version> [<ref>] [--apply]

set -eu

version=${1:?usage: release-tarball.sh <version> [<ref>] [--apply]}
ref=HEAD
apply=0
for arg in "${2:-}" "${3:-}"; do
    case $arg in
        --apply) apply=1 ;;
        '') ;;
        *) ref=$arg ;;
    esac
done

mkdir -p dist
tarball=dist/telltale-$version.tar.gz
# gzip -n omits the timestamp, so the same ref always yields the same bytes.
git archive --format=tar --prefix="telltale-$version/" "$ref" | gzip -n -9 > "$tarball"

hex=$(sha256sum "$tarball" | cut -d' ' -f1)
sri=$(nix hash convert --hash-algo sha256 --to sri "$hex")
nix32=$(nix hash convert --hash-algo sha256 --to nix32 "$hex")
echo "tarball: $tarball (from $(git rev-parse --short "$ref"))"
echo "sha256 (hex):    $hex"
echo "sha256 (SRI):    $sri"
echo "sha256 (base32): $nix32"

if [ "$apply" = 1 ]; then
    sed -i "s|^pkgver=.*|pkgver=$version|; s|^sha256sums=.*|sha256sums=('$hex')|" packaging/PKGBUILD
    sed -i "s|hash = lib.fakeHash;|hash = \"$sri\";|; s|hash = \"sha256-[^\"]*\";|hash = \"$sri\";|; s|version = \"[0-9.]*\";|version = \"$version\";|" packaging/default.nix
    sed -i "s|(base32 \"[0-9a-z]*\")|(base32 \"$nix32\")|; s|(version \"[0-9.]*\")|(version \"$version\")|" packaging/guix.scm
    echo "[OK] wrote the hashes into packaging/PKGBUILD, packaging/default.nix and packaging/guix.scm"
fi
