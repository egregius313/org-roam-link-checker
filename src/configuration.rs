use std::env::current_dir;
use std::fs::File;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_yml::from_reader;

/// The ignore policy needed by link checks, independent of configuration loading.
pub trait Ignore {
    fn exclude(&self, path: &Path) -> bool;
}

/// Application configuration stored in `.link_checker.yml`.
#[derive(Deserialize, Default)]
pub struct Config {
    ignored_paths: Vec<PathBuf>,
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
