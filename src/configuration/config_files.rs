use std::collections::HashSet;
use std::env::current_dir;
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_saphyr::from_reader;

use super::Ignore;
use crate::errors::{ConfigError, ExternalIdError};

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
    #[serde(rename = "md-roam", alias = "md_roam")]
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
    pub fn from_file<P: AsRef<Path>>(file: P) -> Result<Self, ConfigError> {
        let path = file.as_ref();
        let file = File::open(path).map_err(|source| (path.to_owned(), source))?;
        Ok(from_reader(file).map_err(|source| (path.to_owned(), source))?)
    }
}

impl Ignore for Config {
    fn exclude(&self, path: &Path) -> bool {
        self.ignored_paths.iter().any(|ignored| ignored == path)
    }

    fn external_ids(&self) -> Result<HashSet<String>, ExternalIdError> {
        crate::filters::allowed_external_ids::load(&self.allow_ids_from, self.md_roam)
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
