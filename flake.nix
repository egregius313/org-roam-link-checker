{
  description = "Org-roam link checker";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";

  outputs = { nixpkgs, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      pkgsFor = forAllSystems (system: import nixpkgs { inherit system; });
    in
    {
      packages = forAllSystems (system: {
        default = pkgsFor.${system}.callPackage ./package.nix { };
      });

      devShells = forAllSystems (system:
        let pkgs = pkgsFor.${system};
        in {
          default = pkgs.mkShell {
            inputsFrom = [ (pkgs.callPackage ./package.nix { }) ];
            packages = with pkgs; [
              # Rust Toolchain
              cargo
              rustc
              rustfmt
              clippy

              # Development/Issue Tracking
              beads
              just
              prek
            ];
          };
        });
    };
}
