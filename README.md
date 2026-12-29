# link-checker

Checks an Org-roam SQLite database for broken file links and IDs that do not
correspond to a node in the database. It reads the database rather than scanning
Org files directly, so sync the Org-roam database before running it.

## Usage

```text
link-checker [--roam-db <db-path>] [-c <config-file>] [--json] [--suggest-fixes]
             [--allow-ids-from <directory>...] [--md-roam]
```

Use `--roam-db <PATH>` to select a database. Otherwise, the checker searches
`~/.emacs.d`, `~/.config/emacs`, then `$XDG_CONFIG_HOME/emacs` for
`.local/cache/org-roam.db`, using the first database found.

Relative file-link destinations are checked relative to the source file's
directory. Absolute destinations are reported as broken unless ignored, even
if the target exists. Broken file links cause exit status 1. Unknown IDs are
also printed, but do not by themselves cause a nonzero exit status. Database
and other execution errors also produce a nonzero exit status.

## JSON output and fix suggestions

`--json` writes a single JSON object to stdout instead of human-readable messages:

```json
{
  "failedLinks": [
    {
      "kind": "file",
      "source": "/notes/topic.org",
      "destination": "missing.org",
      "suggestedFixes": []
    }
  ]
}
```

`kind` is `file` or `id`. ID destinations retain their database representation
(including the surrounding quotes used by Org-roam). Successful and ignored links
are omitted. When there are no failures, `failedLinks` is empty. Exit statuses
are the same in JSON and text modes; execution errors go to stderr.

Add `--suggest-fixes` to enrich each failed link with likely causes and advice.
It works with either output mode. Each JSON suggestion has a `cause`, `message`,
and, when an existing candidate was found, an absolute `path` plus a
`relativePath` measured from the source file's directory (for example,
`../archive/target.org`). `relativePath` is omitted if a relative path cannot
be represented, such as across Windows drives. Suggestions without a concrete
target omit both path fields. Suggestions cover:

- Existing absolute targets rejected by the relative-link policy.
- Too many or too few leading `../` components.
- Files with the same name elsewhere in the Org-roam database.
- Unknown IDs, for which syncing the database and verifying the ID may help.

Suggestions are heuristics, not guaranteed repairs. The checker never changes
files. It probes ancestor-relative paths and existing database paths, without
recursively searching the filesystem. Without `--suggest-fixes`, every
`suggestedFixes` array is empty; it can also be empty when no candidate is found.

The backend in `src/checker.rs` runs an ordered pipeline of database checks,
followed by an optional pipeline in `src/suggested_fixes/mod.rs`. Each suggestion
heuristic has its own submodule: `absolute_path`, `relative_path_level`,
`moved_file`, and `missing_id`. The shared module handles candidate loading,
path deduplication, and relative-path calculation. New checks and heuristics
can be registered independently of the CLI output format.

Fixes implement the `SuggestedFix` trait (`cause()` and `message()`) and
`serde::Serialize`, and are stored as `SuggestedFixExport(Box<dyn SuggestedFix>)`.
The trait uses the object-safe `erased-serde` serialization interface, which is
automatically implemented for Serde-serializable types. The export wrapper
forwards serialization directly to the concrete fix, so new fix types can add
their own output fields without changing the report. Concrete serializers must
include `cause` and `message` consistent with the trait methods.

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

### IDs from external directories

Use `allow-ids-from` to accept IDs defined in files outside the Org-roam
database. It accepts a single directory or a list; other configuration fields
are optional:

```yaml
allow-ids-from: ../shared-notes
```

```yaml
allow-ids-from:
  - ../shared-notes
  - /home/me/archive
md_roam: true
```

Or supply directories on the command line:

```sh
link-checker --allow-ids-from ../shared-notes /home/me/archive --md-roam
link-checker --allow-ids-from ../shared-notes --allow-ids-from /home/me/archive
```

CLI directories replace the configured list. `--md-roam` enables Markdown
searching in addition to `md_roam: true` (default: false). `allow_ids_from` and
`md-roam` are also accepted as YAML aliases. Relative directory paths, including
those from configuration files, are relative to the current working directory.
`~` and environment variables are not expanded.

When unknown IDs exist, each external `.org` file is read once per run. Only
`:ID:` properties inside `:PROPERTIES:` / `:END:` drawers count, including
heading properties. With Markdown enabled, `.md` files can define a string `id`
in top-level YAML frontmatter delimited by `---` and `---` (or `...`). Plain-text
mentions, nested frontmatter IDs, malformed frontmatter, and partial ID matches
do not count. IDs are matched exactly, ignoring case.

Searching is recursive, respects ignore files, skips hidden files/directories,
and does not follow directory symlinks, like the default `fd` search. No `fd` or
`rg` executables are required. Invalid roots and filesystem read errors are
execution errors; directories are not scanned if the database has no unknown
IDs. Accepted external IDs disappear from both text and JSON failure reports,
without changing the existing exit-status policy or broken-file-link checks.

### Local Development

Supported Architectures:
- x64_64-linux
- aarch64-linux
- aarch64-darwin

```sh
nix develop
just setup
```
