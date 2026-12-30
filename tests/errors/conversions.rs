use link_checker::{
    RoamFile,
    errors::{
        AppError, CheckError, ConfigError, ExternalIdError, FileCheckError, IdCheckError,
        RoamFileError,
    },
};
use std::{error::Error, io, path::PathBuf};

#[test]
fn contextual_conversions_preserve_paths_and_sources() {
    let path = PathBuf::from("config.yml");
    let error: ConfigError = (path.clone(), io::Error::from(io::ErrorKind::NotFound)).into();
    assert!(error.source().is_some());
    assert!(matches!(error, ConfigError::Read { path: actual, source }
        if actual == path && source.kind() == io::ErrorKind::NotFound));
    let parse = serde_saphyr::from_str::<link_checker::configuration::Config>("allow-ids-from: [")
        .err()
        .unwrap();
    let error: ConfigError = (path.clone(), parse).into();
    assert!(error.source().is_some());
    assert!(matches!(error, ConfigError::Parse { path: actual, .. } if actual == path));
    let walk_source = ignore::Error::Io(io::Error::from(io::ErrorKind::PermissionDenied));
    let error: ExternalIdError = (path.clone(), walk_source).into();
    assert!(error.source().is_some());
    assert!(
        matches!(error, ExternalIdError::Walk { path: actual, source: ignore::Error::Io(source) }
        if actual == path && source.kind() == io::ErrorKind::PermissionDenied)
    );
    let error: RoamFileError = (path.clone(), io::Error::from(io::ErrorKind::NotFound)).into();
    assert!(matches!(error, RoamFileError::Resolve { path: actual, .. } if actual == path));
    let error: AppError = (path.clone(), rusqlite::Error::InvalidQuery).into();
    assert!(
        matches!(error, AppError::OpenDatabase { path: actual, source: rusqlite::Error::InvalidQuery } if actual == path)
    );
}

#[test]
fn check_conversions_remain_unambiguous() {
    let file: FileCheckError = rusqlite::Error::InvalidQuery.into();
    let file: CheckError = file.into();
    assert!(matches!(
        file,
        CheckError::File(FileCheckError(rusqlite::Error::InvalidQuery))
    ));
    let id: IdCheckError = rusqlite::Error::InvalidQuery.into();
    let id: CheckError = id.into();
    assert!(matches!(
        id,
        CheckError::Id(IdCheckError(rusqlite::Error::InvalidQuery))
    ));
}

#[test]
fn standard_fallible_path_conversions_agree() {
    let path = PathBuf::from("/notes/file.org");
    let owned = RoamFile::try_from(path.clone()).unwrap();
    let borrowed = RoamFile::try_from(path.as_path()).unwrap();
    let text: RoamFile = "/notes/file.org".try_into().unwrap();
    assert_eq!(owned, borrowed);
    assert_eq!(owned, text);
}

#[test]
fn sql_error_conversions_keep_typed_sources() {
    let error: rusqlite::Error = RoamFileError::MissingQuotes.into();
    match error {
        rusqlite::Error::ToSqlConversionFailure(source) => {
            assert!(matches!(
                source.downcast_ref::<RoamFileError>(),
                Some(RoamFileError::MissingQuotes)
            ));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let error: rusqlite::types::FromSqlError = RoamFileError::MissingQuotes.into();
    match error {
        rusqlite::types::FromSqlError::Other(source) => {
            assert!(matches!(
                source.downcast_ref::<RoamFileError>(),
                Some(RoamFileError::MissingQuotes)
            ));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    let error = conn
        .query_row("SELECT CAST(X'FF' AS TEXT)", [], |row| {
            row.get::<_, RoamFile>(0)
        })
        .unwrap_err();
    match error {
        rusqlite::Error::FromSqlConversionFailure(_, _, source) => {
            assert!(matches!(
                source.downcast_ref::<RoamFileError>(),
                Some(RoamFileError::InvalidUtf8(_))
            ));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}
