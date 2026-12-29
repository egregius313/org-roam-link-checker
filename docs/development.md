# Development

[Project overview](../README.md) · [Design decisions](design.md)

## Build and test

Building requires Rust (edition 2024) and a SQLite development library.

```sh
cargo build
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

## Nix

The flake supports `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.
With Nix flakes enabled, `nix build` builds the executable and
`nix run . -- --help` runs it. The development shell supplies Rust, Cargo,
SQLite build dependencies, and development tools:

```sh
nix develop
just setup
```

With direnv and its Nix integration installed, `direnv allow` activates the shell
automatically. See [`justfile`](../justfile) for development recipes.

## Formatting and hooks

`just setup` installs the configured Git hooks through prek. The underlying
command is `nix develop -c prek install`.

The pre-commit hooks format changed Nix files using the flake's pinned `nixfmt`; the Nix package is built by a pre-push hook. If formatting changes files during a commit, review
and stage them before retrying.

```sh
# Rust and Nix formatting, inside the development shell
just fmt

# Run only the Nix formatting hook on all tracked Nix files
nix develop -c prek run nixfmt --all-files

# Invoke the pinned Nix formatter directly
nixfmt flake.nix package.nix
```

## Domain and issue workflow

Before exploring, read [the glossary](GLOSSARY.md),
[current design decisions](design.md), and any relevant ADRs in `docs/adr/`.
Use [Beads for issue tracking](agents/issue-tracker.md). Domain document consumer
rules live in [`docs/agents/domain.md`](agents/domain.md).
