use crate::support::fixtures::*;
use link_checker::{configuration::Config, pipeline};
use std::fs;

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
    let report = pipeline::check(&f.conn, &Config::from_file(ignore_path).unwrap(), true).unwrap();
    assert!(report.failed_links.is_empty());
}
