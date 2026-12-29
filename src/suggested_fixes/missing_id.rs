use super::{SuggestedFix, SuggestedFixExport};
use crate::checker::{FailedLink, LinkKind};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Serialize)]
struct MissingId {
    cause: &'static str,
    message: &'static str,
}

impl SuggestedFix for MissingId {
    fn cause(&self) -> String {
        self.cause.into()
    }
    fn message(&self) -> String {
        self.message.into()
    }
}

pub(super) fn suggest(link: &mut FailedLink, _: &[PathBuf], _: &mut BTreeSet<PathBuf>) {
    if link.kind == LinkKind::Id {
        link.suggested_fixes.push(SuggestedFixExport(Box::new(MissingId {
            cause: "unknownId",
            message: "The node may have been deleted, its ID changed, or the database may be stale. Sync Org-roam and verify the target node's ID.",
        })));
    }
}
