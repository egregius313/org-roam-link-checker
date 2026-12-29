_install-git-hooks:
    nix develop -c prek install

setup: _install-git-hooks

build:
    cargo build

test: build
    cargo test

fmt:
    cargo fmt
    nixfmt package.nix flake.nix
