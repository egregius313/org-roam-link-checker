# Domain Docs

## Layout

This is a single-context repository:

- `docs/GLOSSARY.md` defines domain vocabulary.
- `docs/design.md` describes current design decisions and constraints.
- `docs/adr/` is the location for architecture decision records when needed.

Keep the glossary under `docs/`, including when using the `domain-modeling`
skill; this repo uses that path instead of the skill's root-file convention.

## Before exploring

Read `docs/GLOSSARY.md`, `docs/design.md`, then ADRs relevant to the area
being investigated.

If a document or directory is absent, proceed silently. Domain documents are
created lazily through the `domain-modeling` skill when terms or decisions
are resolved.

## Vocabulary

Use glossary terms consistently in issues, specifications, proposals,
code, and tests. When a needed concept is missing, assess whether it is a
genuine vocabulary gap to resolve through `domain-modeling`.

## Decisions

Explicitly flag proposals that contradict an existing ADR. Cite the ADR
and explain why reopening the decision may be warranted.
