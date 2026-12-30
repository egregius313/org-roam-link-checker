//! CLI options and configuration files share a small checking policy interface.
pub mod cli;
pub mod config_files;

pub use crate::errors::{ConfigError, ExternalIdError};
pub use config_files::{Config, find_config_file};
use std::{collections::HashSet, path::Path};

/// Discover and load configuration, then apply CLI overrides.
///
/// An explicit path takes precedence over discovery, even if it cannot be read
/// or parsed. Missing or invalid configuration uses defaults. Nonempty CLI
/// directories replace the configured list; `--md-roam` only enables Markdown.
pub fn load_configuration(args: &cli::Args) -> Config {
    let mut config = args
        .config
        .clone()
        .or_else(find_config_file)
        .and_then(|path| Config::from_file(path).ok())
        .unwrap_or_default();
    if !args.allow_ids_from.is_empty() {
        config.allow_ids_from.clone_from(&args.allow_ids_from);
    }
    config.md_roam |= args.md_roam;
    config
}

/// The ignore policy needed by link checks, independent of configuration loading.
pub trait Ignore {
    fn exclude(&self, path: &Path) -> bool;

    /// Loaded at most once per check, and only if ID alerts exist.
    fn external_ids(&self) -> Result<HashSet<String>, ExternalIdError> {
        Ok(HashSet::new())
    }
}
