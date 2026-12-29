use super::add_path;
use crate::checker::{FailedLink, LinkKind};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn suggest(link: &mut FailedLink, _: &[PathBuf], paths: &mut BTreeSet<PathBuf>) {
    if link.kind == LinkKind::File && Path::new(&link.destination).is_absolute() {
        add_path(
            link,
            "absolutePath",
            "The target exists, but absolute links are rejected. Use a path relative to the source file, or ignore this destination.",
            PathBuf::from(&link.destination),
            paths,
        );
    }
}
