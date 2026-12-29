//! Optional, read-only repair suggestions for failed links.
mod absolute_path;
mod missing_id;
mod moved_file;
mod relative_path_level;

use crate::{RoamFile, checker::FailedLink};
use rusqlite::Connection;
use serde::{Serialize, Serializer};
use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

/// A fix controls its own serialized fields as well as its common description.
///
/// [`SuggestedFixExport`] wraps this trait so that suggestion generators can
/// return their own format.
///
/// ### Use of `erased_serde`
///
/// `erased_serde::Serialize` is the dyn-compatible counterpart of
/// `serde::Serialize`; deriving `serde::Serialize` automatically satisfies this
/// supertrait.
pub trait SuggestedFix: erased_serde::Serialize {
    /// Human readable explanation of the issue
    fn cause(&self) -> String;
    /// Human readable message about the issue
    fn message(&self) -> String;
}

/// Serialize the concrete fix directly, without adding a wrapper object.
pub struct SuggestedFixExport(pub Box<dyn SuggestedFix>);

impl Serialize for SuggestedFixExport {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        erased_serde::serialize(self.0.as_ref(), serializer)
    }
}

impl fmt::Debug for SuggestedFixExport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SuggestedFixExport")
            .field("cause", &self.0.cause())
            .field("message", &self.0.message())
            .finish_non_exhaustive()
    }
}

/// A fix for situations where a file appears to have been moved or be referring
/// to a slightly incorrect path.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PathFix {
    cause: String,
    message: String,
    path: PathBuf,
    /// Target relative to the source file's directory, suitable for a file link.
    #[serde(skip_serializing_if = "Option::is_none")]
    relative_path: Option<PathBuf>,
}

impl SuggestedFix for PathFix {
    fn cause(&self) -> String {
        self.cause.clone()
    }
    fn message(&self) -> String {
        self.message.clone()
    }
}

type Suggestion = fn(&mut FailedLink, &[PathBuf], &mut BTreeSet<PathBuf>);

/// A registry of fix suggestions
///
/// ## Plugins
/// TODO: Port this over to a more complete plugin-style architecture.
const SUGGESTIONS: &[Suggestion] = &[
    absolute_path::suggest,
    relative_path_level::suggest,
    moved_file::suggest,
    missing_id::suggest,
];

/// Enrich failures using the ordered heuristics registered in `SUGGESTIONS`.
pub(crate) fn suggest(conn: &Connection, failed_links: &mut [FailedLink]) -> anyhow::Result<()> {
    let known_files = known_files(conn)?;
    for link in failed_links {
        let mut paths = BTreeSet::new();
        for suggest in SUGGESTIONS {
            suggest(link, &known_files, &mut paths);
        }
    }
    Ok(())
}

fn known_files(conn: &Connection) -> anyhow::Result<Vec<PathBuf>> {
    let mut stmt = conn.prepare("SELECT DISTINCT file FROM nodes ORDER BY file")?;
    let rows = stmt.query_map([], |row| Ok(row.get::<_, RoamFile>(0)?.as_ref().to_owned()))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn add_path(
    link: &mut FailedLink,
    cause: &str,
    message: &str,
    path: PathBuf,
    paths: &mut BTreeSet<PathBuf>,
) {
    let Ok(path) = path.canonicalize() else {
        return;
    };
    if !paths.insert(path.clone()) {
        return;
    }
    let relative_path = link.source.parent().and_then(|parent| {
        let base = parent.canonicalize().unwrap_or_else(|_| parent.to_owned());
        pathdiff::diff_paths(&path, base).filter(|relative| relative.is_relative())
    });
    link.suggested_fixes
        .push(SuggestedFixExport(Box::new(PathFix {
            cause: cause.into(),
            message: message.into(),
            path,
            relative_path,
        })));
}
