//! Owned FIFO transport and ordered checks, filters, and optional fixes.
use crate::{
    checks,
    configuration::Ignore,
    filters,
    report::{Alert, Report},
    suggested_fixes,
};
use rusqlite::Connection;
use std::collections::VecDeque;

/// FIFO transport between stages; only report aggregation collects a Vec.
pub(crate) type AlertQueue = VecDeque<Alert>;
pub use crate::errors::PipelineError;

/// Discover and verify links, suppress alerts, then optionally find fixes.
/// Only surviving alerts are enriched and aggregated into the report.
pub fn check(
    conn: &Connection,
    ignore: &dyn Ignore,
    suggest_fixes: bool,
) -> Result<Report, PipelineError> {
    let checked = checks::run(conn)?;
    let filtered = filters::run(ignore, checked)?;
    let fixed = if suggest_fixes {
        suggested_fixes::suggest(conn, filtered)?
    } else {
        filtered
    };
    Ok(fixed.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::LinkKind;
    use std::{cell::Cell, collections::HashSet, path::Path};

    struct Policy(Cell<usize>);
    impl Ignore for Policy {
        fn exclude(&self, path: &Path) -> bool {
            path == Path::new("ignored.org")
        }
        fn external_ids(&self) -> Result<HashSet<String>, crate::errors::ExternalIdError> {
            self.0.set(self.0.get() + 1);
            Ok(HashSet::from(["approved".into()]))
        }
    }

    fn alert(kind: LinkKind, destination: &str) -> Alert {
        Alert {
            kind,
            source: "source.org".into(),
            destination: destination.into(),
            suggested_fixes: Vec::new(),
        }
    }

    #[test]
    fn filters_consume_queues_and_preserve_mixed_survivor_order() {
        let input = AlertQueue::from([
            alert(LinkKind::Id, "\"first\""),
            alert(LinkKind::File, "ignored.org"),
            alert(LinkKind::Id, "\"APPROVED\""),
            alert(LinkKind::File, "missing.org"),
            alert(LinkKind::Id, "\"last\""),
        ]);
        let policy = Policy(Cell::new(0));
        let mut output = filters::run(&policy, input).unwrap();
        assert_eq!(policy.0.get(), 1);
        for destination in ["\"first\"", "missing.org", "\"last\""] {
            assert_eq!(output.pop_front().unwrap().destination, destination);
        }
        assert!(output.pop_front().is_none());
    }

    #[test]
    fn fully_suppressed_queue_skips_fix_database_lookup() {
        let policy = Policy(Cell::new(0));
        let input = AlertQueue::from([alert(LinkKind::File, "ignored.org")]);
        let filtered = filters::run(&policy, input).unwrap();
        assert!(filtered.is_empty());
        assert_eq!(policy.0.get(), 0);
        // No tables: any attempt to load fix candidates would fail.
        let conn = Connection::open_in_memory().unwrap();
        assert!(
            suggested_fixes::suggest(&conn, filtered)
                .unwrap()
                .is_empty()
        );
    }
}
