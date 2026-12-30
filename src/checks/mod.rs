//! Discover links and verify them without suppression policy or fix heuristics.
pub mod file;
pub mod id;

use crate::pipeline::AlertQueue;
use rusqlite::Connection;

type Check = fn(&Connection, &mut AlertQueue) -> anyhow::Result<()>;
const CHECKS: &[Check] = &[file::check, id::check];

pub(crate) fn run(conn: &Connection) -> anyhow::Result<AlertQueue> {
    let mut alerts = AlertQueue::new();
    for check in CHECKS {
        check(conn, &mut alerts)?;
    }
    Ok(alerts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::LinkKind;

    #[test]
    fn checks_emit_initial_alerts_without_filters_or_fixes() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"CREATE TABLE nodes (id TEXT, file TEXT);
               CREATE TABLE links (source TEXT, dest TEXT, type TEXT);
               INSERT INTO nodes VALUES ('"source"', '"/notes/source.org"');
               INSERT INTO links VALUES ('"source"', '"/notes/source.org"', '"file"');
               INSERT INTO links VALUES ('"source"', '"external"', '"id"');"#,
        )
        .unwrap();
        let alerts = run(&conn).unwrap();
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[0].kind, LinkKind::File);
        assert_eq!(alerts[1].kind, LinkKind::Id);
        assert!(alerts.iter().all(|alert| alert.suggested_fixes.is_empty()));
    }
}
