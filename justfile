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
    @for result in result-*; do if [ -L "$result" ]; then unlink "$result" || exit; fi; done

deepclean: clean
    nix store gc
