# link-checker

Find broken file links and unknown IDs in an Org-roam database, with optional
JSON reports and read-only fix suggestions. Sync the Org-roam database before
running the checker.

## Quick start

Build with `cargo build --release` (Rust edition 2024 and SQLite development
libraries required), or use the Nix flake:

```sh
nix run . -- --roam-db /path/to/org-roam.db
nix run . -- --roam-db /path/to/org-roam.db --json --suggest-fixes
```

## Usage

```text
link-checker [--roam-db <path>] [-c <config>] [--json] [--suggest-fixes]
             [--allow-ids-from <directory>...] [--md-roam]
```

- `--roam-db`: select the Org-roam database.
- `-c`, `--config`: select a YAML configuration file.
- `--json`: output a JSON report instead of text.
- `--suggest-fixes`: include read-only repair suggestions.
- `--allow-ids-from`: accept IDs defined in external Org directories.
- `--md-roam`: also recognize external IDs in Markdown YAML frontmatter.

See [Usage and configuration](docs/usage.md) for full details and examples,
or run `link-checker --help`.

Without `--roam-db`, the checker searches standard Emacs configuration locations.
Configuration is read from `.link_checker.yml`, or selected with `--config`:

```yaml
ignored_paths:
  - ../shared/optional.org
allow-ids-from: ../other-notes
md-roam: false
```

Broken file links cause exit status 1. Unknown IDs are reported but do not by
themselves cause a nonzero exit status. The checker never modifies notes.

## Documentation

- [Usage and configuration](docs/usage.md): flags, path resolution, JSON format,
  external IDs, and suggestion limits.
- [Terminology](docs/GLOSSARY.md): the domain vocabulary.
- [Design decisions](docs/design.md): checking policies and extension interfaces.
- [Development](docs/development.md): Nix, tests, formatting, and Git hooks.
