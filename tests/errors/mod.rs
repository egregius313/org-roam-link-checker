mod conversions;

use crate::support::fixtures::Fixture;
use link_checker::{
    RoamFile,
    configuration::Config,
    errors::{
        CheckError, ConfigError, ExternalIdError, FilterError, FixError, PipelineError,
        RoamFileError,
    },
    pipeline,
};
use rusqlite::Connection;
use std::{error::Error, fs, io, path::PathBuf};

#[test]
fn configuration_errors_distinguish_read_and_parse_with_paths() {
    let f = Fixture::new();
    let path = f.root.join("config.yml");
    let error = Config::from_file(&path).err().unwrap();
    assert!(error.source().is_some());
    match error {
        ConfigError::Read {
            path: actual,
            source,
        } => {
            assert_eq!(actual, path);
            assert_eq!(source.kind(), io::ErrorKind::NotFound);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    fs::write(&path, "allow-ids-from: [").unwrap();
    assert!(
        matches!(Config::from_file(&path), Err(ConfigError::Parse { path: actual, .. }) if actual == path)
    );
}

#[test]
fn pipeline_errors_identify_failed_checks() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(matches!(
        pipeline::check(&conn, &Config::default(), false),
        Err(PipelineError::Checks(CheckError::File(_)))
    ));
    conn.execute_batch("CREATE TABLE nodes (id TEXT, file); CREATE TABLE links (source TEXT, dest TEXT, type TEXT);
        INSERT INTO nodes VALUES ('\"source\"', 42);
        INSERT INTO links VALUES ('\"source\"', '\"unknown\"', '\"id\"');").unwrap();
    assert!(matches!(
        pipeline::check(&conn, &Config::default(), false),
        Err(PipelineError::Checks(CheckError::Id(_)))
    ));
}

#[test]
fn pipeline_preserves_external_indexing_errors() {
    let f = Fixture::new();
    f.link("id", "unknown");
    let mut config = Config::default();
    let root = f.root.join("external");
    config.allow_ids_from = vec![root.clone()];
    assert!(matches!(pipeline::check(&f.conn, &config, false),
        Err(PipelineError::Filters(FilterError::ExternalIds(ExternalIdError::InvalidRoot { path }))) if path == root));
    fs::create_dir(&root).unwrap();
    let note = root.join("invalid.org");
    fs::write(&note, [0xff]).unwrap();
    let error = pipeline::check(&f.conn, &config, false).unwrap_err();
    assert!(error.source().unwrap().source().unwrap().source().is_some());
    assert!(matches!(error,
        PipelineError::Filters(FilterError::ExternalIds(ExternalIdError::Read { path, source }))
        if path == note && source.kind() == io::ErrorKind::InvalidData));
}

#[test]
fn fix_candidate_errors_are_distinct_from_check_failures() {
    let f = Fixture::new();
    f.link("id", "unknown");
    f.conn
        .execute("INSERT INTO nodes VALUES ('\"unlinked\"', 42)", [])
        .unwrap();
    assert!(pipeline::check(&f.conn, &Config::default(), false).is_ok());
    assert!(matches!(
        pipeline::check(&f.conn, &Config::default(), true),
        Err(PipelineError::Fixes(FixError::Candidates(_)))
    ));
}

#[test]
fn relative_roam_file_failures_return_context_instead_of_panicking() {
    let f = Fixture::new();
    let path = PathBuf::from(format!(
        "missing-{}.org",
        f.root.file_name().unwrap().to_string_lossy()
    ));
    assert!(
        matches!(RoamFile::try_new(&path), Err(RoamFileError::Resolve { path: actual, source })
        if actual == path && source.kind() == io::ErrorKind::NotFound)
    );
}

#[test]
fn malformed_database_paths_expose_typed_conversion_errors() {
    let conn = Connection::open_in_memory().unwrap();
    let error = conn
        .query_row("SELECT 'unquoted.org'", [], |row| row.get::<_, RoamFile>(0))
        .unwrap_err();
    match error {
        rusqlite::Error::FromSqlConversionFailure(_, _, source) => {
            assert!(matches!(
                source.downcast_ref::<RoamFileError>(),
                Some(RoamFileError::MissingQuotes)
            ));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_fail_sql_binding_without_panicking() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let path = PathBuf::from(OsString::from_vec(b"/notes/\xff.org".to_vec()));
    let file = RoamFile::try_new(path.clone()).unwrap();
    let conn = Connection::open_in_memory().unwrap();
    let error = conn
        .query_row("SELECT ?1", [&file], |row| row.get::<_, String>(0))
        .unwrap_err();
    match error {
        rusqlite::Error::ToSqlConversionFailure(source) => {
            assert!(
                matches!(source.downcast_ref::<RoamFileError>(), Some(RoamFileError::NonUtf8 { path: actual }) if actual == &path)
            );
        }
        other => panic!("unexpected error: {other:?}"),
    }
}
