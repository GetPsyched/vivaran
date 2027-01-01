# Everything needed to build and test Vivaran, including a linker and, on macOS,
# the SDK.
#
# This is not a flake on purpose. Nix can't read this repository's SHA-256 Git
# format, and a `path:` flake would copy `private/` into the Nix store, which
# every user of the computer can read.
let
  # nixpkgs-unstable. To update, change both the revision and the hash.
  nixpkgs = fetchTarball {
    url = "https://github.com/NixOS/nixpkgs/archive/2996381a2e5e795cb45c4fa0d24255d4684a71f1.tar.gz";
    sha256 = "sha256-xQAWkXG5n1Reh5VymMyQsbUHhemRqeKTVYo7jw7jr1o=";
  };
in
{
  pkgs ? import nixpkgs { },
}:
pkgs.mkShell {
  packages = [
    pkgs.cargo
    pkgs.clippy
    pkgs.rustc
    pkgs.rustfmt
  ]
  ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.libiconv ];
}
