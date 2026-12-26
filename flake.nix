{
  description = "Tarkka, a review-first Git client";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{ flake-parts, rust-overlay, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      perSystem =
        { system, ... }:
        let
          pkgs = import inputs.nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };
          linuxLibraries = with pkgs; [
            fontconfig
            libxkbcommon
            wayland
            libGL
            vulkan-loader
            libX11
            libxcb
            libXcursor
            libXi
            libXrandr
          ];
          tarkka =
            let
              toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
              rustPlatform = pkgs.makeRustPlatform {
                cargo = toolchain;
                rustc = toolchain;
              };
              runtimeLibraries = linuxLibraries;
            in
            rustPlatform.buildRustPackage {
              pname = "tarkka";
              version = (pkgs.lib.importTOML ./crates/tarkka/Cargo.toml).package.version;
              src = inputs.self;

              cargoLock = {
                lockFile = ./Cargo.lock;
                allowBuiltinFetchGit = true;
              };
              # Mock rendering needs a headless GPU, which the Nix build sandbox has no access to.
              cargoTestFlags = [
                "-p"
                "tarkka"
                "--bins"
              ];

              nativeBuildInputs = [
                pkgs.pkg-config
              ]
              ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.makeWrapper ];
              buildInputs =
                pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux runtimeLibraries
                ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.apple-sdk ];

              postFixup = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                wrapProgram $out/bin/tarkka \
                  --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibraries}
              '';

              postInstall = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                install -Dm644 crates/tarkka/resources/linux/tarkka.desktop \
                  $out/share/applications/tarkka.desktop
                install -Dm644 assets/icon.png \
                  $out/share/icons/hicolor/256x256/apps/tarkka.png
              '';

              meta = {
                description = "A review-first Git client";
                homepage = "https://github.com/Pensive-Software/Tarkka";
                mainProgram = "tarkka";
              };
            };
        in
        {
          devShells.default = pkgs.mkShell {
            packages =
              (with pkgs; [
                (rust-bin.fromRustupToolchainFile ./rust-toolchain.toml)
                clang
                cmake
                pkg-config
                openssl
                trunk
              ])
              ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux linuxLibraries;

            shellHook = ''
              ${pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath linuxLibraries}${"\${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"}"
              ''}
            '';
          };

          packages = {
            default = tarkka;
            inherit tarkka;
          };
        };
    };
}
