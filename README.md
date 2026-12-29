# link-checker

Checks an Org-roam SQLite database for broken file links and IDs that do not
correspond to a node in the database. It reads the database rather than scanning
Org files directly, so sync the Org-roam database before running it.

## Usage

```text
link-checker [--roam-db <db-path>] [-c <config-file>]
```

The executable can be built and run with Cargo. Building requires Rust (edition
2024) and a SQLite development library.

### Nix

The flake supports x86_64 Linux, aarch64 Linux, and aarch64 macOS. With Nix
flakes enabled, use `nix build` to build the executable or `nix run . -- --help`
to run it. `nix develop` provides Rust, Cargo, and the SQLite build dependencies;
run `cargo test --locked` inside the shell. Alternatively, with direnv and its
Nix integration installed, run `direnv allow` to enter the shell automatically.

Use `--roam-db <PATH>` to select a database. Otherwise, the checker searches
`~/.emacs.d`, `~/.config/emacs`, then `$XDG_CONFIG_HOME/emacs` for
`.local/cache/org-roam.db`, using the first database found.

Relative file-link destinations are checked relative to the source file's
directory. Absolute destinations are reported as broken unless ignored, even
if the target exists. Broken file links cause exit status 1. Unknown IDs are
also printed, but do not by themselves cause a nonzero exit status. Database
and other execution errors also produce a nonzero exit status.

## Configuration file

The optional YAML configuration file is named `.link_checker.yml`. The checker
looks in the current working directory, then each parent directory, and uses the
first file found. Alternatively, specify a file explicitly:

```sh
link-checker --config ../.link_checker.yml
```

The short form is `-c`.

An explicit path is relative to the current working directory. If no file is
found, or the selected file cannot be read or parsed, the checker silently uses
a default configuration with an empty ignore list. It does not fall back to
another file after a selected file fails to load.

The `configuration` module owns configuration loading and discovery through
`Config::from_file` and `find_config_file`. `Config` implements the `Ignore`
trait (`exclude(&Path)`), so the checker depends only on the ignore policy,
not on YAML or the concrete configuration type.

### Ignored paths

Use `ignored_paths` to list file-link destinations to exclude from checking:

```yaml
ignored_paths:
  - missing-document.pdf
  - ../shared/optional.org
  - /absolute/path/to/external-file
```

Each entry is compared against the destination stored in the database before it
is resolved relative to the source file. Entries are path matches, not globs or
directory prefixes: listing a directory does not ignore its contents. Paths are
not canonicalized, and `~` and environment variables are not expanded. Use the
same relative or absolute destination form as the link. Ignoring a file path
does not suppress unknown-ID reports.

For an empty list, use `ignored_paths: []`.
