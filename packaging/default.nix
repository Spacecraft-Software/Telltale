# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Nix package for Telltale (TLT-SRS-100). Builds the release tarball,
# checked against its hash; the flake passes `localSrc` to build the
# working tree instead. From a flake (e.g. Steelbore OS Bravais):
#   telltale = pkgs.callPackage ./packaging/default.nix { };
{
  lib,
  rustPlatform,
  fetchurl,
  texinfo,
  localSrc ? null,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "telltale";
  version = "0.1.0";

  src =
    if localSrc != null then
      localSrc
    else
      fetchurl {
        url = "https://github.com/Spacecraft-Software/Telltale/releases/download/v${finalAttrs.version}/telltale-${finalAttrs.version}.tar.gz";
        # Set by scripts/release-tarball.sh at each release.
        hash = lib.fakeHash;
      };
  # Must be the Cargo.lock of the source above: update both at each release.
  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ texinfo ];

  # Only the binary; the other workspace members are libraries.
  cargoBuildFlags = [
    "-p"
    "telltale"
  ];
  # Tests that need a session bus, strace or a display run in CI; the
  # package build runs the self-contained crates.
  cargoTestFlags = [
    "-p"
    "telltale-core"
    "-p"
    "telltale-theme"
  ];

  # Icons are rendered at build time by a build-only example; the manual is
  # built with makeinfo at zero warnings (TLT-SRS-102, TLT-SRS-106).
  postBuild = ''
    cargo run --offline -p telltale-theme --example export_hicolor -- hicolor
    sh scripts/build-manual.sh info
  '';

  # Autostart entry, systemd user unit, icons, Info manual and docs
  # (TLT-SRS-103, -105, -106, -113). NixOS registers share/info in the
  # system Info directory when documentation.info.enable is set.
  postInstall = ''
    PREFIX=$out BINDIR=$out/bin SYSCONFDIR=$out/etc sh scripts/install-data.sh hicolor
  '';

  meta = {
    description = "Shows whether the session is Wayland, Wayland with XWayland, or X11";
    homepage = "https://Telltale.SpacecraftSoftware.org/";
    license = lib.licenses.gpl3Plus;
    mainProgram = "telltale";
    platforms = lib.platforms.linux;
  };
})
