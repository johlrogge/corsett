{ pkgs, inputs, ... }:
{
  # corsett: shortening and fitting text into columns, for terminal tools. See src/lib.rs.

  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };

  packages = with pkgs; [
    just # the recipes in the justfile
    git
    gitflow
    inputs.claude-code-nix.packages.${pkgs.stdenv.hostPlatform.system}.default
  ];

  # Formats Rust code before each commit.
  git-hooks.hooks.rustfmt.enable = true;

  # Ludwig as it was last built in its own repo, until it is a package of its own.
  scripts.ludwig.exec = ''
    exec "$HOME/projects/ludwig/target/debug/ludwig" "$@"
  '';
}
