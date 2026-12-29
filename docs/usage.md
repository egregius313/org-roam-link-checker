# Usage and Configuration

[Project overview](../README.md) · [Terminology](GLOSSARY.md) · [Design decisions](design.md)

Sync Org-roam before checking: the database supplies the links to inspect.
External directories can supply additional valid ID definitions, but their links
are not checked.

```text
link-checker [--roam-db <db-path>] [-c <config-file>] [--json] [--suggest-fixes]
             [--allow-ids-from <directory>...] [--md-roam]
```

Run `link-checker --help` for the CLI reference.

## Database and file links

Use `--roam-db <PATH>` to select a database. Otherwise, the checker searches
`~/.emacs.d`, `~/.config/emacs`, then `$XDG_CONFIG_HOME/emacs` for
`.local/cache/org-roam.db`, using the first database found.

Relative file-link destinations are checked relative to the source file's
directory. Absolute destinations are reported as broken unless ignored, even
if the target exists.

Broken file links cause exit status 1. Unknown IDs are reported but do not by
themselves cause a nonzero exit status. Database and other execution errors
produce a nonzero exit status, with diagnostics on stderr. These rules apply
to both text and JSON output.

## JSON output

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

`kind` is `file` or `id`. ID destinations retain their database representation,
including the surrounding quotes used by Org-roam. Successful and ignored links
are omitted. When there are no failures, `failedLinks` is empty.

## Suggested fixes

`--suggest-fixes` adds likely causes and advice to failures in either output
mode. Each JSON suggestion has a `cause` and `message`. When an existing target
is found, it also has an absolute `path` and a `relativePath` measured from the
source file's directory, such as `../archive/target.org`. `relativePath` is
omitted if it cannot be represented, such as across Windows drives. Suggestions
without a concrete target omit both path fields.

Suggestions cover:

- Existing absolute targets rejected by the relative-link policy.
- Too many or too few leading `../` components.
- Files with the same name elsewhere in the Org-roam database.
- Unknown IDs, for which syncing the database and verifying the ID may help.

Suggestions are heuristics, not guaranteed repairs. The checker never changes
files. Relative-path suggestions probe ancestor-relative paths; moved-file
suggestions use existing database paths rather than a recursive filesystem
search. Without `--suggest-fixes`, every `suggestedFixes` array is empty. It can
also be empty when no candidate is found.

## Configuration file

The optional YAML configuration file is named `.link_checker.yml`. Discovery
starts in the working directory, then visits each parent, using the first file
found. Alternatively, select a file explicitly with `--config` or `-c`:

```sh
link-checker --config ../.link_checker.yml
```

An explicit path is relative to the working directory. All fields are optional.
If no file is found, or the selected file cannot be read or parsed, the checker
silently uses defaults. It does not fall back to another file after a selected
file fails to load.

### Ignored paths

Use `ignored_paths` to exclude file-link destinations:

```yaml
ignored_paths:
  - missing-document.pdf
  - ../shared/optional.org
  - /absolute/path/to/external-file
```

Each entry is compared against the destination stored in the database, before
resolution relative to the source file. Entries are path matches, not globs or
directory prefixes: listing a directory does not ignore its contents. Paths are
not canonicalized, and `~` and environment variables are not expanded. Use the
same relative or absolute destination form as the link. Ignoring a file path
does not suppress unknown-ID reports.

The default is an empty list; write it explicitly as `ignored_paths: []`.

### IDs from external directories

`allow-ids-from` accepts a single directory or a list:

```yaml
allow-ids-from: ../shared-notes
```

```yaml
allow-ids-from:
  - ../shared-notes
  - /home/me/archive
md_roam: true
```

The equivalent CLI options support multiple or repeated directories:

```sh
link-checker --allow-ids-from ../shared-notes /home/me/archive --md-roam
link-checker --allow-ids-from ../shared-notes --allow-ids-from /home/me/archive
```

CLI directories replace the configured list. `--md-roam` enables Markdown
searching in addition to `md_roam: true` (default: false). `allow_ids_from` and
`md-roam` are accepted as YAML aliases. Relative directory paths, including those
in configuration files, are relative to the working directory. `~` and
environment variables are not expanded.

When unknown IDs exist, each external `.org` file is read once per run. Only
`:ID:` properties inside complete `:PROPERTIES:` / `:END:` drawers count.
File-level drawers must precede other content (blank lines and comments may come
first). Heading drawers must immediately follow the heading or its planning line
(`SCHEDULED:`, `DEADLINE:`, or `CLOSED:`), without an intervening blank line.
Drawer markers and property names are case-insensitive and may be indented.
Unclosed drawers, drawers containing non-property lines, and drawer-like text in
`example`, `src`, `export`, or `comment` blocks do not define IDs. Literal blocks
are skipped through their matching end marker; an unclosed literal block is
conservatively skipped through the end of the file.

With Markdown enabled, `.md` files can define a string `id`
in top-level YAML frontmatter delimited by `---` and `---` (or `...`). Plain-text
mentions, nested frontmatter IDs, malformed frontmatter, and partial ID matches
do not count. IDs are matched exactly, ignoring case.

Searching is recursive, respects ignore files, skips hidden files/directories,
and does not follow directory symlinks, like the default `fd` search. No `fd` or
`rg` executables are required. Invalid roots and filesystem read errors are
execution errors; directories are not scanned if the database has no unknown
IDs. Accepted external IDs disappear from text and JSON failure reports,
without changing the exit-status policy or broken-file-link checks.
