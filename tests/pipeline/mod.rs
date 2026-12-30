use crate::support::fixtures::*;
use link_checker::{
    configuration::Ignore,
    pipeline,
    report::{Alert, LinkKind},
};
use std::path::Path;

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
fn pipeline_accepts_an_ignore_policy_without_configuration() {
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
    let report = pipeline::check(&f.conn, &IgnoreOptional, false).unwrap();
    assert_eq!(report.failed_links.len(), 2);
    assert_eq!(report.failed_links[0].destination, "missing.org");
    assert_eq!(report.failed_links[1].kind, LinkKind::Id);
}

#[test]
fn filters_only_initial_alerts_and_fixes_only_survivors() {
    use std::{cell::Cell, collections::HashSet};
    struct Policy {
        lookups: Cell<usize>,
    }
    impl Ignore for Policy {
        fn exclude(&self, path: &Path) -> bool {
            // Existing relative targets never become alerts for filtering.
            assert_ne!(path, Path::new("source.org"));
            path == Path::new("optional.org")
        }
        fn external_ids(&self) -> Result<HashSet<String>, link_checker::errors::ExternalIdError> {
            self.lookups.set(self.lookups.get() + 1);
            Ok(HashSet::from(["APPROVED".into()]))
        }
    }
    let f = Fixture::new();
    f.link("file", "source.org");
    f.link("file", "optional.org");
    f.link("id", "approved");
    f.link("id", "unknown");
    let policy = Policy {
        lookups: Cell::new(0),
    };
    let report = pipeline::check(&f.conn, &policy, true).unwrap();
    assert_eq!(policy.lookups.get(), 1);
    assert_eq!(report.failed_links.len(), 1);
    let alert: &Alert = &report.failed_links[0];
    assert_eq!(alert.destination, "\"unknown\"");
    assert_eq!(alert.suggested_fixes[0].0.cause(), "unknownId");
    assert!(!report.has_broken_files());
}
