use link_checker::{
    checker::{FailedLink, LinkKind, Report},
    suggested_fixes::{SuggestedFix, SuggestedFixExport},
};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenameFix {
    cause: String,
    message: String,
    replacement: String,
    confidence: f64,
}

impl SuggestedFix for RenameFix {
    fn cause(&self) -> String {
        self.cause.clone()
    }
    fn message(&self) -> String {
        self.message.clone()
    }
}

#[derive(Serialize)]
struct ResyncFix {
    cause: String,
    message: String,
    command: String,
}

impl SuggestedFix for ResyncFix {
    fn cause(&self) -> String {
        self.cause.clone()
    }
    fn message(&self) -> String {
        self.message.clone()
    }
}

#[test]
fn heterogeneous_fixes_export_their_concrete_fields_without_a_wrapper() {
    let fixes = vec![
        SuggestedFixExport(Box::new(RenameFix {
            cause: "renamed".into(),
            message: "Update the destination".into(),
            replacement: "new.org".into(),
            confidence: 0.9,
        })),
        SuggestedFixExport(Box::new(ResyncFix {
            cause: "staleDatabase".into(),
            message: "Sync the database".into(),
            command: "org-roam-db-sync".into(),
        })),
    ];
    assert_eq!(fixes[0].0.cause(), "renamed");
    assert_eq!(fixes[1].0.message(), "Sync the database");
    let report = Report {
        failed_links: vec![FailedLink {
            kind: LinkKind::File,
            source: "/notes/source.org".into(),
            destination: "old.org".into(),
            suggested_fixes: fixes,
        }],
    };
    let expected = serde_json::json!([
        {"cause": "renamed", "message": "Update the destination", "replacement": "new.org", "confidence": 0.9},
        {"cause": "staleDatabase", "message": "Sync the database", "command": "org-roam-db-sync"}
    ]);
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["failedLinks"][0]["suggestedFixes"], expected);
    // Forwarding is serializer-independent, not a conversion through JSON.
    let yaml = serde_saphyr::to_string(&report).unwrap();
    let yaml_value: serde_json::Value = serde_saphyr::from_str(&yaml).unwrap();
    assert_eq!(yaml_value, json);
}

#[test]
fn serialization_errors_are_forwarded() {
    struct InvalidFix;
    impl Serialize for InvalidFix {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("invalid fix"))
        }
    }
    impl SuggestedFix for InvalidFix {
        fn cause(&self) -> String {
            "invalid".into()
        }
        fn message(&self) -> String {
            "Cannot export".into()
        }
    }
    let fix = SuggestedFixExport(Box::new(InvalidFix));
    assert!(
        serde_json::to_string(&fix)
            .unwrap_err()
            .to_string()
            .contains("invalid fix")
    );
}
