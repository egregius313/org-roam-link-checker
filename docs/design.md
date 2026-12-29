# Design Decisions

[Terminology](GLOSSARY.md) · [Usage and configuration](usage.md)

These notes describe the current design and its constraints. They are not a
historical ADR log; future architecture decisions can be recorded in `docs/adr/`.

## Database-led checks, explicit external ID sources

The Org-roam database supplies the links under test. External directories supply
additional ID definitions only; they do not become additional link sources.
A stale database can therefore still produce misleading results: users must sync
Org-roam before checking.

External ID lookup indexes eligible files once, only when database-unknown IDs
exist. The in-process search avoids invoking `fd` and `rg` for every missing ID.
Definitions must occur in Org property drawers or optional Markdown YAML
frontmatter; ordinary mentions cannot authorize an ID. This is stricter than a
text search and avoids accepting a link merely because another note mentions it.
The resulting index uses memory proportional to the collected IDs.

## Separate checking, suggestions, and presentation

[`src/checker.rs`](../src/checker.rs) runs ordered database checks and produces a
report. Suggestions enrich its failures only when requested. Text and JSON
rendering consume the same report, so their failure classification and exit
policy remain aligned.

[`src/suggested_fixes/mod.rs`](../src/suggested_fixes/mod.rs) registers the ordered
heuristics. Each heuristic has its own submodule: `absolute_path`,
`relative_path_level`, `moved_file`, and `missing_id`. Shared code loads candidate
database paths, deduplicates canonical target paths per failure, and calculates
paths relative to the source file's directory.

The relative-path heuristic uses a `BTreeSet` to collect ancestor-relative
candidates and tries removing leading parent-directory components. It is not
limited to one level. Moved-file suggestions inspect same-name database targets,
not an unrestricted recursive search. These are read-only heuristics: a matching
filename or existing path is not proof of the user's intended target.

## Dynamic suggestion exports

`SuggestedFix` exposes `cause()` and `message()`. Concrete fixes also implement
Serde serialization and are stored as `SuggestedFixExport(Box<dyn SuggestedFix>)`.
The trait uses the object-safe `erased-serde` interface because Serde's
`Serialize` trait cannot be used directly as a trait-object supertrait.

The export wrapper forwards serialization to the concrete fix without adding
another object layer. New fix types can add output fields without changing the
report structure. Each concrete serializer is responsible for emitting `cause`
and `message` consistently with the trait methods. This favors extensibility
over enforcing a closed, uniform set of fix fields.

## Configuration behind the Ignore interface

[`src/configuration.rs`](../src/configuration.rs) owns configuration parsing and
discovery through `Config::from_file` and `find_config_file`. `Config` implements
`Ignore`: file-path exclusions are exposed through `exclude(&Path)` and external
ID definitions through `external_ids()`.

The checker accepts an ignore policy rather than knowing about YAML loading.
Other callers can supply a policy without constructing a configuration file.

## Existing checking policies

- Relative file destinations resolve from the source file's directory. Absolute
  destinations remain failures unless ignored, even when their targets exist.
- Ignored paths match the stored destination before resolution, not directory
  trees or globs.
- Unknown IDs are reported but do not alone cause a nonzero exit status. Broken
  file links and execution errors do. This preserves the existing CLI behavior;
  callers must inspect reports if unknown IDs should fail their workflow.
- Suggestions never edit notes or database contents. Reports are advisory.

The full user-visible rules, configuration precedence, and output shape are
specified in [the usage reference](usage.md).
