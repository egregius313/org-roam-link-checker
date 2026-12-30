use crate::support::fixtures::*;
use std::{fs, path::Path};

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
