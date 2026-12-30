use link_checker::report::{Alert, LinkKind, Report};

fn alert(kind: LinkKind, destination: &str) -> Alert {
    Alert {
        kind,
        source: "source.org".into(),
        destination: destination.into(),
        suggested_fixes: Vec::new(),
    }
}

#[test]
fn aggregation_preserves_alert_order_and_serialization() {
    let report: Report = [
        alert(LinkKind::Id, "\"unknown\""),
        alert(LinkKind::File, "missing.org"),
    ]
    .into_iter()
    .collect();
    assert!(report.has_broken_files());
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "failedLinks": [
                {"kind": "id", "source": "source.org", "destination": "\"unknown\"", "suggestedFixes": []},
                {"kind": "file", "source": "source.org", "destination": "missing.org", "suggestedFixes": []}
            ]
        })
    );
}

#[test]
fn empty_and_id_only_reports_do_not_have_broken_files() {
    let empty: Report = std::iter::empty::<Alert>().collect();
    assert!(!empty.has_broken_files());
    let ids: Report = [alert(LinkKind::Id, "\"unknown\"")].into_iter().collect();
    assert!(!ids.has_broken_files());
}
