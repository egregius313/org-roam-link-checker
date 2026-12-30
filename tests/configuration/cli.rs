use crate::support::fixtures::*;
use std::{fs, process::Command};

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
