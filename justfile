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

clean:
    @echo Cleaning cargo cache...
    @cargo clean
    @echo Removing result result-*
    @[ -d result ] && unlink result || true
    @[ -d result-* ] && unlink result-* || true

deepclean: clean
    nix store gc
