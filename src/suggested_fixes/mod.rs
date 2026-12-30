//! Fix stage: optional, read-only repair suggestions for surviving alerts.
mod absolute_path;
mod missing_id;
mod moved_file;
mod relative_path_level;

use crate::{RoamFile, pipeline::AlertQueue, report::FailedLink};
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

pub use crate::errors::FixError;

type Suggestion = fn(&mut FailedLink, &[PathBuf], &mut BTreeSet<PathBuf>);

/// Ordered fix heuristics, each examining one surviving alert.
const SUGGESTIONS: &[Suggestion] = &[
    absolute_path::suggest,
    relative_path_level::suggest,
    moved_file::suggest,
    missing_id::suggest,
];

/// Read surviving alerts from the input queue and write enriched alerts in order.
pub(crate) fn suggest(conn: &Connection, mut input: AlertQueue) -> Result<AlertQueue, FixError> {
    if input.is_empty() {
        return Ok(input);
    }
    let known_files = known_files(conn)?;
    let mut output = AlertQueue::new();
    while let Some(mut alert) = input.pop_front() {
        let mut paths = BTreeSet::new();
        for suggest in SUGGESTIONS {
            suggest(&mut alert, &known_files, &mut paths);
        }
        output.push_back(alert);
    }
    Ok(output)
}

fn known_files(conn: &Connection) -> rusqlite::Result<Vec<PathBuf>> {
    let mut stmt = conn.prepare("SELECT DISTINCT file FROM nodes ORDER BY file")?;
    let rows = stmt.query_map([], |row| Ok(row.get::<_, RoamFile>(0)?.as_ref().to_owned()))?;
    rows.collect::<Result<_, _>>()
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
