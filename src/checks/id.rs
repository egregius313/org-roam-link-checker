//! Discover ID links whose destinations are absent from the database.
pub use crate::errors::IdCheckError;
use crate::{
    RoamFile,
    pipeline::AlertQueue,
    report::{Alert, LinkKind},
};
use rusqlite::Connection;

pub(super) fn check(conn: &Connection, alerts: &mut AlertQueue) -> Result<(), IdCheckError> {
    let mut stmt = conn.prepare(
        r#"SELECT nodes.file, links.dest FROM links JOIN nodes ON nodes.id = links.source
           WHERE links.type = '"id"' AND links.dest NOT IN (SELECT id FROM nodes)
           ORDER BY nodes.file, links.dest"#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Alert {
            kind: LinkKind::Id,
            source: row.get::<_, RoamFile>(0)?.as_ref().to_owned(),
            destination: row.get(1)?,
            suggested_fixes: Vec::new(),
        })
    })?;
    for row in rows {
        alerts.push_back(row?);
    }
    Ok(())
}
