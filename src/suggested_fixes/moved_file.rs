use super::add_path;
use crate::checker::{FailedLink, LinkKind};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn suggest(
    link: &mut FailedLink,
    known_files: &[PathBuf],
    paths: &mut BTreeSet<PathBuf>,
) {
    if link.kind != LinkKind::File {
        return;
    }
    let destination = PathBuf::from(&link.destination);
    let Some(name) = destination.file_name() else {
        return;
    };
    for candidate in known_files {
        if candidate.file_name() == Some(name) && candidate.is_file() {
            add_path(
                link,
                "movedFile",
                "A file with the same name exists at another database path. It may have moved; verify it and update the link.",
                candidate.clone(),
                paths,
            );
        }
    }
}
