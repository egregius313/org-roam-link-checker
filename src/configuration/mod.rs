//! CLI options and configuration files share a small checking policy interface.
pub mod cli;
pub mod config_files;

pub use config_files::{Config, find_config_file};
use std::{collections::HashSet, path::Path};

/// The ignore policy needed by link checks, independent of configuration loading.
pub trait Ignore {
    fn exclude(&self, path: &Path) -> bool;

    /// Loaded at most once per check, and only if ID alerts exist.
    fn external_ids(&self) -> anyhow::Result<HashSet<String>> {
        Ok(HashSet::new())
    }
}
