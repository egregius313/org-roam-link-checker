use crate::support::fixtures::*;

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
