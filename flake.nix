{
  description = "Org-roam link checker";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = forAllSystems (system: import nixpkgs { inherit system; });
    in
    {
      packages = forAllSystems (system: {
        default = pkgsFor.${system}.callPackage ./package.nix { };
      });

      formatter = forAllSystems (system: pkgsFor.${system}.nixfmt);

      devShells = forAllSystems (
        system:
        let
          pkgs = pkgsFor.${system};
        in
        {
          default = pkgs.mkShell {
            inputsFrom = [ (pkgs.callPackage ./package.nix { }) ];
            packages = with pkgs; [
              # Rust Toolchain
              cargo
              rustc
              rustfmt
              clippy
              nixfmt

              # Development/Issue Tracking
              nixpkgs.legacyPackages.${system}.beads
              nixpkgs.legacyPackages.${system}.just
              nixpkgs.legacyPackages.${system}.prek
            ];
          };
        }
      );
    };
}
