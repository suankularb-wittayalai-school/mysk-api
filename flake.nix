{
  description = "MySK API Rust Dev Environment";

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.zst";
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    git-hooks = {
      url = "github:cachix/git-hooks.nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      fenix,
      git-hooks,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];

      forEachSystem = nixpkgs.lib.genAttrs systems;

      toolchainFor = forEachSystem (
        system:
        fenix.packages.${system}.fromToolchainFile {
          file = ./rust-toolchain.toml;
          sha256 = "sha256-+xUr6Al1wZSqX8aEsq7DpuFOK4Ve/i+qTl+K5uWQ9GM=";
        }
      );
    in
    {
      checks = forEachSystem (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          toolchain = toolchainFor.${system};
          cargoDeps = pkgs.rustPlatform.importCargoLock {
            lockFile = ./Cargo.lock;
          };
        in
        {
          pre-commit = git-hooks.lib.${system}.run {
            src = ./.;
            settings.rust.check.cargoDeps = cargoDeps;
            hooks = {
              clippy = {
                enable = true;
                settings.extraArgs = "--no-deps";
                packageOverrides.cargo = toolchain;
                packageOverrides.clippy = toolchain;
              };
              rustfmt = {
                enable = true;
                packageOverrides.rustfmt = toolchain;
              };
            };
          };
        }
      );

      devShells = forEachSystem (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          toolchain = toolchainFor.${system};
          pre-commit = self.checks.${system}.pre-commit;
        in
        {
          default = pkgs.mkShell {
            name = "mysk-rs";
            packages =
              (with pkgs; [
                cargo-watch
                sqlx-cli
                pkg-config
              ])
              ++ [ toolchain ]
              ++ pre-commit.enabledPackages;

            shellHook = ''
              echo -e "Welcome to the \e[0;35mMy\e[0;36mSK\e[0m API Rust development environment!"
              export CARGO_BUILD_TARGET="${pkgs.stdenv.hostPlatform.rust.rustcTarget}"
            '';
          };
        }
      );
    };
}
