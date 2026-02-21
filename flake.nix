{
  description = "SecretSpec with Doppler provider";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system);
    in
    {
      packages = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = self.packages.${system}.secretspec;

          secretspec = pkgs.rustPlatform.buildRustPackage {
            pname = "secretspec";
            version = "0.6.2";
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;

            # Build only the CLI binary
            cargoBuildFlags = [ "-p" "secretspec" ];

            # Required for keyring support on Linux
            nativeBuildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              pkgs.pkg-config
            ];

            buildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              pkgs.dbus
            ] ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isDarwin [
              pkgs.darwin.Security
              pkgs.darwin.SystemConfiguration
            ];

            # Run tests
            doCheck = true;

            meta = with pkgs.lib; {
              description = "Declarative secrets, every environment, any provider";
              homepage = "https://github.com/cachix/secretspec";
              license = licenses.asl20;
              mainProgram = "secretspec";
            };
          };

          secretspec-derive = pkgs.rustPlatform.buildRustPackage {
            pname = "secretspec-derive";
            version = "0.6.2";
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "secretspec-derive" ];

            meta = with pkgs.lib; {
              description = "Procedural macros for SecretSpec";
              homepage = "https://github.com/cachix/secretspec";
              license = licenses.asl20;
            };
          };
        });

      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              rust-analyzer
            ] ++ lib.optionals stdenv.hostPlatform.isLinux [
              pkg-config
              dbus
            ] ++ lib.optionals stdenv.hostPlatform.isDarwin [
              libiconv
            ];

            # For keyring on Linux
            LD_LIBRARY_PATH = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux
              "${pkgs.dbus}/lib";
          };
        });

      overlays.default = final: prev: {
        secretspec = self.packages.${final.system}.secretspec;
      };
    };
}
