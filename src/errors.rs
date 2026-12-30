//! Typed failures at configuration, storage, indexing, and pipeline seams.
use std::{io, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Reading configuration from {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Parsing configuration from {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: Box<serde_saphyr::Error>,
    },
}

// Contextual conversions retain paths; raw I/O errors alone cannot supply them.
impl From<(PathBuf, io::Error)> for ConfigError {
    fn from((path, source): (PathBuf, io::Error)) -> Self {
        Self::Read { path, source }
    }
}

impl From<(PathBuf, serde_saphyr::Error)> for ConfigError {
    fn from((path, source): (PathBuf, serde_saphyr::Error)) -> Self {
        Self::Parse {
            path,
            source: Box::new(source),
        }
    }
}

#[derive(Debug, Error)]
pub enum ExternalIdError {
    #[error("External ID directory is not a directory: {}", .path.display())]
    InvalidRoot { path: PathBuf },
    #[error("Searching external IDs in {path}: {source}")]
    Walk {
        path: PathBuf,
        #[source]
        source: ignore::Error,
    },
    #[error("Resolving external note {path}: {source}")]
    Resolve {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Reading external IDs from {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl From<(PathBuf, ignore::Error)> for ExternalIdError {
    fn from((path, source): (PathBuf, ignore::Error)) -> Self {
        Self::Walk { path, source }
    }
}

#[derive(Debug, Error)]
#[error("Checking file links: {0}")]
pub struct FileCheckError(#[from] pub rusqlite::Error);

#[derive(Debug, Error)]
#[error("Checking ID links: {0}")]
pub struct IdCheckError(#[from] pub rusqlite::Error);

#[derive(Debug, Error)]
pub enum CheckError {
    #[error(transparent)]
    File(#[from] FileCheckError),
    #[error(transparent)]
    Id(#[from] IdCheckError),
}

#[derive(Debug, Error)]
pub enum FilterError {
    #[error("Loading allowed external IDs: {0}")]
    ExternalIds(#[from] ExternalIdError),
}

#[derive(Debug, Error)]
pub enum FixError {
    #[error("Loading suggested-fix file candidates: {0}")]
    Candidates(#[from] rusqlite::Error),
}

#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("Check stage failed: {0}")]
    Checks(#[from] CheckError),
    #[error("Filter stage failed: {0}")]
    Filters(#[from] FilterError),
    #[error("Suggested-fix stage failed: {0}")]
    Fixes(#[from] FixError),
}

#[derive(Debug, Error)]
pub enum DbDiscoveryError {
    #[error(
        "Org-roam database not found; checked: no locations (home and XDG_CONFIG_HOME unavailable)"
    )]
    NoLocations,
    #[error("Org-roam database not found; checked: {}", .checked.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", "))]
    NotFound { checked: Vec<PathBuf> },
}

#[derive(Debug, Error)]
pub enum RoamFileError {
    #[error("Resolving Org-roam path {path}: {source}")]
    Resolve {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Org-roam path is not valid UTF-8: {}", .path.display())]
    NonUtf8 { path: PathBuf },
    #[error("Org-roam database file value must be UTF-8")]
    InvalidUtf8(#[from] std::str::Utf8Error),
    #[error("Org-roam database file value must have surrounding double quotes")]
    MissingQuotes,
}

impl From<(PathBuf, io::Error)> for RoamFileError {
    fn from((path, source): (PathBuf, io::Error)) -> Self {
        Self::Resolve { path, source }
    }
}

impl From<RoamFileError> for rusqlite::Error {
    fn from(error: RoamFileError) -> Self {
        Self::ToSqlConversionFailure(Box::new(error))
    }
}

impl From<RoamFileError> for rusqlite::types::FromSqlError {
    fn from(error: RoamFileError) -> Self {
        Self::Other(Box::new(error))
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Discovery(#[from] DbDiscoveryError),
    #[error("Opening Org-roam database {path}: {source}")]
    OpenDatabase {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error(transparent)]
    Pipeline(#[from] PipelineError),
    #[error("Serializing report or suggested fix: {0}")]
    Output(#[from] serde_json::Error),
}

impl From<(PathBuf, rusqlite::Error)> for AppError {
    fn from((path, source): (PathBuf, rusqlite::Error)) -> Self {
        Self::OpenDatabase { path, source }
    }
}
