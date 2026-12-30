pub use crate::errors::RoamFileError;
use rusqlite::types::{Assign, FromSql, ToSql};
use std::path::{Path, PathBuf};

/// A wrapper around [`PathBuf`] to represent a file in the org-roam system.
///
/// The path is always absolute.
///
/// The path is stored in the database with double quotes around it, so when converting to and from SQL,
/// we need to add or remove the quotes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct RoamFile(PathBuf);

impl std::fmt::Display for RoamFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.display())
    }
}

impl AsRef<Path> for RoamFile {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl RoamFile {
    /// Keep absolute paths as supplied; resolve existing relative paths.
    pub fn try_new(path: impl Into<PathBuf>) -> Result<Self, RoamFileError> {
        let path = path.into();
        if path.is_absolute() {
            return Ok(Self(path));
        }
        Ok(Self(path.canonicalize().map_err(|source| (path, source))?))
    }

    fn from_sql_text(bytes: &[u8]) -> Result<Self, RoamFileError> {
        let text = std::str::from_utf8(bytes)?;
        let text = text
            .strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .ok_or(RoamFileError::MissingQuotes)?;
        Ok(Self(PathBuf::from(text)))
    }
}

impl TryFrom<PathBuf> for RoamFile {
    type Error = RoamFileError;
    fn try_from(path: PathBuf) -> Result<Self, Self::Error> {
        Self::try_new(path)
    }
}

impl TryFrom<&Path> for RoamFile {
    type Error = RoamFileError;
    fn try_from(path: &Path) -> Result<Self, Self::Error> {
        Self::try_new(path)
    }
}

impl TryFrom<&str> for RoamFile {
    type Error = RoamFileError;
    fn try_from(path: &str) -> Result<Self, Self::Error> {
        Self::try_new(path)
    }
}

impl ToSql for RoamFile {
    fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
        let text = self.0.to_str().ok_or_else(|| RoamFileError::NonUtf8 {
            path: self.0.clone(),
        })?;
        let path = format!(r#""{}""#, text);
        path.to_sql(assign)
    }
}

impl FromSql for RoamFile {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        use rusqlite::types::{FromSqlError::InvalidType, ValueRef::Text};

        let Text(s) = value else {
            return Err(InvalidType);
        };

        Ok(Self::from_sql_text(s)?)
    }
}
