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

## Checks, filters, fixes, then reporting

[`src/pipeline.rs`](../src/pipeline.rs) owns FIFO transport and orchestrates
three ordered stages:

1. [`checks`](../src/checks/mod.rs) discover database links and initially
   verify them, emitting alerts without consulting suppression policy.
2. [`filters`](../src/filters/mod.rs) suppress alerts for ignored file
   destinations and approved external IDs (`allow-ids-from`). External IDs are
   indexed once, only if ID alerts exist. Filters preserve surviving alert order.
3. [`suggested_fixes`](../src/suggested_fixes/mod.rs) examines each surviving
   alert with ordered read-only heuristics, only when requested. Suppressed
   alerts never receive fixes; an empty alert list skips this stage entirely.

Stages communicate through owned FIFO queues (`VecDeque<Alert>`), not a shared
mutable alert vector. Checks write initial alerts to a queue. Each filter reads
its input queue from the front and writes survivors to a fresh output queue;
fixes do the same while enriching each alert. Queue ownership passes between
stages, preserving deterministic order without threads or an async runtime.
These synchronous queues buffer alerts; they do not provide concurrent streaming
or backpressure. Only final report aggregation collects alerts into a vector.

[`src/report.rs`](../src/report.rs) owns alert types, report aggregation through
`FromIterator<Alert>`, serialization, and broken-file classification. Surviving
alerts are aggregated in `Report::failed_links`, preserving the existing
`failedLinks` output field. Report aggregation accepts an iterator and does not
depend on the pipeline queue type. `Alert` is the shared stage model;
`FailedLink` remains a compatibility alias. Text and JSON rendering consume the
same report, so their failure classification and exit policy remain aligned.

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

## Module and test layout

```text
src/
├── pipeline.rs                    # queue transport and stage orchestration
├── report.rs                      # alert types, aggregation, classification
├── checks/{file,id}.rs            # initial verification
├── filters/allowed_external_ids.rs # external-ID suppression
├── filters/ignored_paths.rs       # exact-path suppression
├── filters/external_ids.rs        # private Org/Markdown indexing
├── suggested_fixes/               # read-only heuristics
├── configuration/cli.rs           # command-line options
├── configuration/config_files.rs  # YAML loading and discovery
└── roam_db/                       # storage types and database discovery
    └── roam_file.rs
```

`tests/integration.rs` groups tests under matching `checks`, `filters`,
`configuration`, `roam_db`, and `suggested_fixes` directories. Shared database
fixtures live in `tests/support`; cross-stage assertions live in
`tests/pipeline`, while `tests/report` verifies aggregation and report behavior.
Internal queue and database-discovery tests remain next to their implementation.
Callers use `pipeline::check` and report types from `report` directly;
`configuration::Config` and root-level `RoamFile` imports remain available.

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

[`src/configuration/config_files.rs`](../src/configuration/config_files.rs) owns
configuration parsing and discovery through `Config::from_file` and
`find_config_file`. [`configuration/cli.rs`](../src/configuration/cli.rs) defines
the CLI options. [`configuration::load_configuration`](../src/configuration/mod.rs)
selects an explicit or discovered file, loads it (using defaults on failure),
and applies CLI overrides. CLI directories replace configured directories;
`--md-roam` enables Markdown without disabling a configured `true`. The canonical
YAML key is `md-roam`, with `md_roam` retained as an alias. The binary calls this
loader rather than duplicating merge logic.

[`roam_db`](../src/roam_db/mod.rs) owns database path discovery and the quoted
`RoamFile` storage type. `Config` implements
`Ignore`: file-path exclusions are exposed through `exclude(&Path)` and external
ID definitions through `external_ids()`.

The checker accepts an ignore policy rather than knowing about YAML loading.
Other callers can supply a policy without constructing a configuration file.

## Typed failures

[`src/errors.rs`](../src/errors.rs) enumerates failures with `thiserror`, keeping
paths and underlying errors available through `std::error::Error::source`.
Module seams return specific enums rather than `anyhow::Result`:

| Seam | Error | Distinctions |
| --- | --- | --- |
| `Config::from_file` | `ConfigError` | read versus YAML parse, including path |
| external ID indexing / `Ignore::external_ids` | `ExternalIdError` | invalid root, walk, resolve, read |
| checks | `CheckError` | file versus ID database checks |
| filters | `FilterError` | external indexing failure |
| fixes | `FixError` | database candidate lookup |
| `pipeline::check` | `PipelineError` | checks, filters, or fixes stage |
| database discovery | `DbDiscoveryError` | no candidate locations versus no database found |
| `RoamFile::try_new` | `RoamFileError` | failed relative-path resolution |
| executable | `AppError` | discovery, database open, pipeline, JSON output |

`RoamFile::try_new` replaces the old panicking `From` conversion. SQL conversion
traits retain rusqlite's required error types, with typed `RoamFileError` sources
for non-UTF-8 paths and malformed quoted database strings. SQL checks and candidate
queries use rusqlite's typed errors internally; `FileCheckError` and
`IdCheckError` distinguish the check and derive `From<rusqlite::Error>`.
`CheckError` then derives conversions from those distinct errors, so ordered
checks propagate with `?` instead of a separate error-mapping registry.
Tests match variants and inspect source chains rather than relying only on
formatted strings.

Contextual `From<(PathBuf, Source)>` conversions are provided where the source
uniquely identifies the operation: configuration read/parse, directory walking,
path resolution, and database opening. Call sites attach the path and let `?`
select the typed variant. External note reads and resolutions both originate in
`io::Error`, so those mappings remain explicit rather than assigning an
ambiguous blanket conversion.

`RoamFile` supports `TryFrom<PathBuf>`, `TryFrom<&Path>`, and `TryFrom<&str>` as
well as `try_new`. `RoamFileError` converts into rusqlite's SQL-binding and
SQL-reading error types without losing the underlying typed source, letting
SQL adapters use `?` instead of repeated manual boxing.

This does not change intentional suppression policies: `load_configuration`
still falls back to defaults on read/parse failure, malformed external frontmatter
still does not define an ID, and unavailable suggestion candidates are skipped.
Callers needing strict configuration handling can use `Config::from_file`.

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
