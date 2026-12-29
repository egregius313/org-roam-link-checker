# Issue Tracker

This repo uses Beads (`bd`) as its authoritative issue tracker.

Before issue operations, read `.agents/skills/beads/SKILL.md` and run
`bd prime` for the current workflow.

## Operations

- Find ready work: `bd ready`.
- List open issues: `bd list --status=open`.
- Read an issue: `bd show <id>`.
- Create an issue:
  `bd create --title="Title" --description="Context and acceptance criteria" --type=task --priority=2`.
- Claim work: `bd update <id> --claim`.
- Update progress: `bd update <id> --notes="Progress and remaining work"`.
- Complete verified work: `bd close <id> --reason="Outcome and validation"`.

Use Beads issue IDs in specifications, dependencies, and handoffs.
Use Beads rather than GitHub Issues or local Markdown for task tracking.

Issues live in the local Dolt database. `.beads/issues.jsonl` is a
passive export, not the source of truth. Follow the repository's active
profile for commits and remote synchronization; setup grants no additional
permission to commit, push, or sync.
