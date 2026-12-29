use super::add_path;
use crate::checker::{FailedLink, LinkKind};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

pub(super) fn suggest(link: &mut FailedLink, _: &[PathBuf], paths: &mut BTreeSet<PathBuf>) {
    let destination = PathBuf::from(&link.destination);
    if link.kind != LinkKind::File || destination.is_absolute() {
        return;
    }
    let Some(parent) = link.source.parent().map(Path::to_owned) else {
        return;
    };
    // Try both too few and too many leading ../ components, without walking directories.
    let mut suffix = destination.as_path();
    let mut candidates = BTreeSet::new();
    loop {
        for base in parent.ancestors() {
            candidates.insert(base.join(suffix));
        }
        let mut components = suffix.components();
        if components.next() != Some(Component::ParentDir) {
            break;
        }
        suffix = components.as_path();
    }
    for candidate in candidates {
        if candidate.exists() {
            add_path(
                link,
                "relativePathLevel",
                "The target may use the wrong number of parent-directory components. Link to this path relative to the source file.",
                candidate,
                paths,
            );
        }
    }
}
