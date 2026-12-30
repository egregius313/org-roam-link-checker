//! Report aggregation, serialized alert types, and failure classification.
use crate::suggested_fixes::SuggestedFixExport;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Surviving alerts, retaining the existing report field name.
    pub failed_links: Vec<Alert>,
}

impl FromIterator<Alert> for Report {
    fn from_iter<T: IntoIterator<Item = Alert>>(alerts: T) -> Self {
        Self {
            failed_links: alerts.into_iter().collect(),
        }
    }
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

/// An initially failed link, which may be suppressed or enriched with fixes.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub kind: LinkKind,
    pub source: PathBuf,
    pub destination: String,
    pub suggested_fixes: Vec<SuggestedFixExport>,
}

/// Compatibility name for callers of the original checker interface.
pub type FailedLink = Alert;
