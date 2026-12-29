# Domain Docs

## Layout

This is a single-context repository:

- `GLOSSARY.md` at the repository root defines domain vocabulary.
- `docs/adr/` contains architecture decision records.

## Before exploring

Read `GLOSSARY.md`, then ADRs relevant to the area being investigated.

If either location is absent, proceed silently. Domain documents are
created lazily through the `domain-modeling` skill when terms or decisions
are resolved.

## Vocabulary

Use glossary terms consistently in issues, specifications, proposals,
code, and tests. When a needed concept is missing, assess whether it is a
genuine vocabulary gap to resolve through `domain-modeling`.

## Decisions

Explicitly flag proposals that contradict an existing ADR. Cite the ADR
and explain why reopening the decision may be warranted.
