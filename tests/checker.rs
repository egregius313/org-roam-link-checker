use link_checker::{
    checker,
    configuration::{Config, Ignore},
};
use rusqlite::{Connection, params};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture {
    root: PathBuf,
    conn: Connection,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "link-checker-integration-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("notes")).unwrap();
        let conn = Connection::open(root.join("roam.db")).unwrap();
        conn.execute_batch("CREATE TABLE nodes (id TEXT, file TEXT); CREATE TABLE links (source TEXT, dest TEXT, type TEXT);").unwrap();
        let fixture = Self { root, conn };
        fixture.node("source", "notes/source.org");
        fixture
    }
    fn node(&self, id: &str, file: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        self.conn
            .execute(
                "INSERT INTO nodes VALUES (?1, ?2)",
                params![format!("\"{id}\""), format!("\"{}\"", path.display())],
            )
            .unwrap();
    }
    fn link(&self, kind: &str, destination: &str) {
        self.conn
            .execute(
                "INSERT INTO links VALUES ('\"source\"', ?1, ?2)",
                params![format!("\"{destination}\""), format!("\"{kind}\"")],
            )
            .unwrap();
    }
    fn report(&self, suggest: bool) -> checker::Report {
        checker::check(&self.conn, &Config::default(), suggest).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn checks_files_and_ids_and_serializes_empty_suggestions() {
    let f = Fixture::new();
    f.link("file", "source.org");
    f.link("file", "missing.org");
    f.link("id", "source");
    f.link("id", "unknown");
    let report = f.report(false);
    assert!(report.has_broken_files());
    assert_eq!(report.failed_links.len(), 2);
    let json = serde_json::to_value(report).unwrap();
    assert_eq!(json["failedLinks"][0]["kind"], "file");
    assert_eq!(
        json["failedLinks"][0]["suggestedFixes"],
        serde_json::json!([])
    );
    assert_eq!(json["failedLinks"][1]["kind"], "id");
}

#[test]
fn suggests_wrong_relative_levels_and_moved_files() {
    let f = Fixture::new();
    f.node("target", "target.org");
    f.node("moved", "archive/moved.org");
    f.link("file", "target.org");
    f.link("file", "../../target.org");
    f.link("file", "old/moved.org");
    let report = f.report(true);
    assert_eq!(report.failed_links.len(), 3);
    for link in &report.failed_links {
        assert_eq!(link.suggested_fixes.len(), 1, "{link:?}");
        let fix = serde_json::to_value(&link.suggested_fixes[0]).unwrap();
        assert!(Path::new(fix["path"].as_str().unwrap()).exists());
        let expected_relative = if link.destination.contains("moved") {
            Path::new("../archive/moved.org")
        } else {
            Path::new("../target.org")
        };
        assert_eq!(fix["relativePath"].as_str(), expected_relative.to_str());
        assert_eq!(
            fix["cause"],
            if link.destination.contains("moved") {
                "movedFile"
            } else {
                "relativePathLevel"
            }
        );
    }
}

#[test]
fn relative_paths_probe_ancestor_levels_without_database_targets() {
    for (destination, targets, replacements) in [
        (
            "target.pdf",
            vec!["notes/target.pdf"],
            vec!["../target.pdf"],
        ),
        (
            "./target.pdf",
            vec!["notes/target.pdf"],
            vec![".././target.pdf"],
        ),
        (
            "../target.pdf",
            vec!["target.pdf", "notes/deep/target.pdf"],
            vec!["../../target.pdf", "./target.pdf"],
        ),
        ("target.pdf", vec!["target.pdf"], vec!["../../target.pdf"]),
        ("missing.pdf", vec![], vec![]),
    ] {
        let f = Fixture::new();
        let source = f.root.join("notes/deep/source.org");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "").unwrap();
        f.conn
            .execute(
                "UPDATE nodes SET file = ?1",
                [format!("\"{}\"", source.display())],
            )
            .unwrap();
        for target in &targets {
            fs::write(f.root.join(target), "").unwrap();
        }
        f.link("file", destination);
        assert!(f.report(false).failed_links[0].suggested_fixes.is_empty());
        let report = f.report(true);
        assert_eq!(report.failed_links.len(), 1);
        let fixes = &report.failed_links[0].suggested_fixes;
        assert_eq!(fixes.len(), replacements.len(), "{destination}: {fixes:?}");
        for (fix, replacement) in fixes.iter().zip(replacements) {
            assert_eq!(fix.0.cause(), "relativePathLevel");
            let fix = serde_json::to_value(fix).unwrap();
            let expected = source
                .parent()
                .unwrap()
                .join(replacement)
                .canonicalize()
                .unwrap();
            assert_eq!(fix["path"].as_str(), expected.to_str());
            let relative = Path::new(fix["relativePath"].as_str().unwrap());
            assert!(relative.is_relative());
            assert_eq!(
                source
                    .parent()
                    .unwrap()
                    .join(relative)
                    .canonicalize()
                    .unwrap(),
                expected
            );
        }
    }
}

#[test]
fn relative_path_suggestions_are_exposed_in_json() {
    let f = Fixture::new();
    fs::write(f.root.join("target.pdf"), "").unwrap();
    f.link("file", "target.pdf");
    let output = cli(&f.root.join("roam.db"), &["--json", "--suggest-fixes"]);
    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let fix = &value["failedLinks"][0]["suggestedFixes"][0];
    assert_eq!(fix["cause"], "relativePathLevel");
    assert_eq!(fix["relativePath"], "../target.pdf");
    let text = cli(&f.root.join("roam.db"), &["--suggest-fixes"]);
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains("Relative path: ../target.pdf")
    );
    assert_eq!(
        fix["path"],
        f.root
            .join("target.pdf")
            .canonicalize()
            .unwrap()
            .to_str()
            .unwrap()
    );
}

#[test]
fn absolute_links_remain_broken_and_ignores_are_respected() {
    let f = Fixture::new();
    let source = f.root.join("notes/source.org");
    f.link("file", source.to_str().unwrap());
    let report = f.report(true);
    assert_eq!(
        report.failed_links[0].suggested_fixes[0].0.cause(),
        "absolutePath"
    );
    assert_eq!(
        serde_json::to_value(&report.failed_links[0].suggested_fixes[0]).unwrap()["relativePath"],
        "source.org"
    );
    let ignore_path = f.root.join("ignore.yml");
    fs::write(
        &ignore_path,
        format!("ignored_paths:\n  - {}\n", source.display()),
    )
    .unwrap();
    let report = checker::check(&f.conn, &Config::from_file(ignore_path).unwrap(), true).unwrap();
    assert!(report.failed_links.is_empty());
}

#[test]
fn unknown_ids_are_not_fatal_and_have_advice_when_requested() {
    let f = Fixture::new();
    f.link("id", "unknown");
    let report = f.report(true);
    assert!(!report.has_broken_files());
    assert_eq!(
        report.failed_links[0].suggested_fixes[0].0.cause(),
        "unknownId"
    );
    let fix = serde_json::to_value(&report.failed_links[0].suggested_fixes[0]).unwrap();
    assert!(fix.get("path").is_none());
    assert!(fix.get("relativePath").is_none());
}

#[test]
fn checker_accepts_an_ignore_policy_without_configuration() {
    struct IgnoreOptional;
    impl Ignore for IgnoreOptional {
        fn exclude(&self, path: &Path) -> bool {
            path == Path::new("optional.org")
        }
    }
    let f = Fixture::new();
    f.link("file", "optional.org");
    f.link("file", "missing.org");
    f.link("id", "unknown");
    let report = checker::check(&f.conn, &IgnoreOptional, false).unwrap();
    assert_eq!(report.failed_links.len(), 2);
    assert_eq!(report.failed_links[0].destination, "missing.org");
    assert_eq!(report.failed_links[1].kind, checker::LinkKind::Id);
}

#[test]
fn configuration_exposes_exact_path_ignore_policy() {
    let f = Fixture::new();
    let config_path = f.root.join("config.yml");
    fs::write(
        &config_path,
        "ignored_paths:\n  - optional.org\n  - assets\n",
    )
    .unwrap();
    let config = Config::from_file(&config_path).unwrap();
    assert!(config.exclude(Path::new("optional.org")));
    assert!(!config.exclude(Path::new("../optional.org")));
    assert!(!config.exclude(Path::new("assets/optional.org")));
    assert!(!Config::default().exclude(Path::new("optional.org")));
    fs::write(&config_path, "ignored_paths: [").unwrap();
    assert!(Config::from_file(&config_path).is_err());
}

#[test]
fn cli_loads_configuration_with_config_flags_and_parent_discovery() {
    let f = Fixture::new();
    f.link("file", "optional.org");
    let config_path = f.root.join(".link_checker.yml");
    fs::write(&config_path, "ignored_paths:\n  - optional.org\n").unwrap();
    let db = f.root.join("roam.db");
    for flag in ["--config", "-c"] {
        let output = cli(&db, &["--json", flag, config_path.to_str().unwrap()]);
        assert!(output.status.success(), "{flag}: {:?}", output.stderr);
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(json, serde_json::json!({"failedLinks": []}));
    }
    let output = Command::new(env!("CARGO_BIN_EXE_link-checker"))
        .current_dir(f.root.join("notes"))
        .arg("--roam-db")
        .arg(&db)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json, serde_json::json!({"failedLinks": []}));

    // An explicitly selected missing or invalid file still uses an empty config,
    // rather than falling back to the discovered parent config.
    let selected = f.root.join("selected.yml");
    for contents in [None, Some("ignored_paths: [")] {
        if let Some(contents) = contents {
            fs::write(&selected, contents).unwrap();
        }
        let output = Command::new(env!("CARGO_BIN_EXE_link-checker"))
            .current_dir(f.root.join("notes"))
            .arg("--roam-db")
            .arg(&db)
            .arg("--json")
            .arg("--config")
            .arg(&selected)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(json["failedLinks"][0]["destination"], "optional.org");
    }
}

#[test]
fn cli_rejects_removed_ignore_file_flags() {
    let f = Fixture::new();
    for flag in ["-i", "--ignore-file-path"] {
        let output = cli(&f.root.join("roam.db"), &[flag, "config.yml"]);
        assert_eq!(output.status.code(), Some(2), "{flag}");
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("unexpected argument")
        );
    }
}

fn cli(db: &Path, flags: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_link-checker"))
        .arg("--roam-db")
        .arg(db)
        .args(flags)
        .output()
        .unwrap()
}

#[test]
fn cli_outputs_one_json_object_and_preserves_exit_status() {
    let f = Fixture::new();
    let db = f.root.join("roam.db");
    let output = cli(&db, &["--json"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value, serde_json::json!({"failedLinks": []}));
    f.link("id", "unknown");
    assert!(cli(&db, &["--json"]).status.success());
    f.link("file", "missing.org");
    let output = cli(&db, &["--json", "--suggest-fixes"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["failedLinks"].as_array().unwrap().len(), 2);
    let output = cli(&db, &[]);
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Broken link:")
    );
}
