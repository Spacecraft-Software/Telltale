# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
{
  description = "Telltale: is this session Wayland, Wayland with XWayland, or X11?";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.callPackage ./packaging/default.nix {
          localSrc = nixpkgs.lib.cleanSource self;
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = [
            pkgs.cargo
            pkgs.clippy
            pkgs.dbus
            pkgs.reuse
            pkgs.rustc
            pkgs.rustfmt
            pkgs.shellcheck
            pkgs.strace
            pkgs.texinfo
          ];
        };
      });
    };
}
