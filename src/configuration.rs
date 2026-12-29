use std::collections::HashSet;
use std::env::current_dir;
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_saphyr::from_reader;

/// The ignore policy needed by link checks, independent of configuration loading.
pub trait Ignore {
    fn exclude(&self, path: &Path) -> bool;

    /// IDs defined outside the database that should not be reported as missing.
    /// Called at most once per check, and only when unknown database IDs exist.
    fn external_ids(&self) -> anyhow::Result<HashSet<String>> {
        Ok(HashSet::new())
    }
}

/// Application configuration stored in `.link_checker.yml`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Config {
    ignored_paths: Vec<PathBuf>,
    #[serde(
        rename = "allow-ids-from",
        alias = "allow_ids_from",
        deserialize_with = "directories"
    )]
    pub allow_ids_from: Vec<PathBuf>,
    #[serde(alias = "md-roam")]
    pub md_roam: bool,
}

fn directories<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Directories {
        One(PathBuf),
        Many(Vec<PathBuf>),
    }
    Ok(match Directories::deserialize(deserializer)? {
        Directories::One(path) => vec![path],
        Directories::Many(paths) => paths,
    })
}

impl Config {
    pub fn from_file<P: AsRef<Path>>(file: P) -> anyhow::Result<Self> {
        let file = File::open(file)?;
        Ok(from_reader(file)?)
    }
}

impl Ignore for Config {
    fn exclude(&self, path: &Path) -> bool {
        self.ignored_paths.iter().any(|ignored| ignored == path)
    }

    fn external_ids(&self) -> anyhow::Result<HashSet<String>> {
        crate::external_ids::load(&self.allow_ids_from, self.md_roam)
    }
}

pub fn find_config_file() -> Option<PathBuf> {
    let mut path = current_dir().ok()?;

    loop {
        let config = path.join(".link_checker.yml");
        if config.exists() {
            return Some(config);
        }
        path = path.parent()?.to_owned();
    }
}
