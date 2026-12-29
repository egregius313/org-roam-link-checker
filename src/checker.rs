//! Database checks and optional, read-only repair suggestions.
use crate::{RoamFile, configuration::Ignore, suggested_fixes};
use rusqlite::Connection;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub use crate::suggested_fixes::{SuggestedFix, SuggestedFixExport};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub failed_links: Vec<FailedLink>,
}

impl Report {
    /// Preserve the CLI's convention: unknown IDs alone are not fatal.
    pub fn has_broken_files(&self) -> bool {
        self.failed_links
            .iter()
            .any(|link| link.kind == LinkKind::File)
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    File,
    Id,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedLink {
    pub kind: LinkKind,
    pub source: PathBuf,
    pub destination: String,
    pub suggested_fixes: Vec<SuggestedFixExport>,
}

struct Context<'a> {
    conn: &'a Connection,
    ignore: &'a dyn Ignore,
}

type Check = fn(&Context<'_>, &mut Vec<FailedLink>) -> anyhow::Result<()>;
const CHECKS: &[Check] = &[check_files, check_ids];

/// Run independent checks in order, then optionally enrich their failures.
/// Add new database checks to `CHECKS`; repair heuristics live in `suggested_fixes`.
pub fn check(
    conn: &Connection,
    ignore: &dyn Ignore,
    suggest_fixes: bool,
) -> anyhow::Result<Report> {
    let context = Context { conn, ignore };
    let mut failed_links = Vec::new();
    for check in CHECKS {
        check(&context, &mut failed_links)?;
    }
    if suggest_fixes {
        suggested_fixes::suggest(conn, &mut failed_links)?;
    }
    Ok(Report { failed_links })
}

fn check_files(context: &Context<'_>, failures: &mut Vec<FailedLink>) -> anyhow::Result<()> {
    let mut stmt = context.conn.prepare(
        r#"SELECT nodes.file, links.dest FROM nodes JOIN links ON nodes.id = links.source
           WHERE links.type = '"file"' ORDER BY nodes.file, links.dest"#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, RoamFile>(0)?, row.get::<_, RoamFile>(1)?))
    })?;
    for row in rows {
        let (source, destination) = row?;
        let source = source.as_ref();
        let destination = destination.as_ref();
        if context.ignore.exclude(destination) {
            continue;
        }
        if destination.is_absolute()
            || !source
                .parent()
                .unwrap_or(Path::new("."))
                .join(destination)
                .exists()
        {
            failures.push(FailedLink {
                kind: LinkKind::File,
                source: source.to_owned(),
                destination: destination.to_string_lossy().into_owned(),
                suggested_fixes: Vec::new(),
            });
        }
    }
    Ok(())
}

fn check_ids(context: &Context<'_>, failures: &mut Vec<FailedLink>) -> anyhow::Result<()> {
    let mut stmt = context.conn.prepare(
        r#"SELECT nodes.file, links.dest FROM links JOIN nodes ON nodes.id = links.source
           WHERE links.type = '"id"' AND links.dest NOT IN (SELECT id FROM nodes)
           ORDER BY nodes.file, links.dest"#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(FailedLink {
            kind: LinkKind::Id,
            source: row.get::<_, RoamFile>(0)?.as_ref().to_owned(),
            destination: row.get(1)?,
            suggested_fixes: Vec::new(),
        })
    })?;
    let missing = rows.collect::<Result<Vec<_>, _>>()?;
    if missing.is_empty() {
        return Ok(());
    }
    let external_ids: std::collections::HashSet<_> = context
        .ignore
        .external_ids()?
        .into_iter()
        .map(|id| id.to_lowercase())
        .collect();
    for link in missing {
        // Org-roam stores IDs as quoted Lisp strings. Preserve that representation
        // in reports, but compare the actual ID against external properties.
        let id = serde_json::from_str::<String>(&link.destination)
            .unwrap_or_else(|_| link.destination.clone());
        if !external_ids.contains(&id.to_lowercase()) {
            failures.push(link);
        }
    }
    Ok(())
}
