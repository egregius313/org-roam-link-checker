//! Verify database file links without applying suppression policy.
pub use crate::errors::FileCheckError;
use crate::{
    RoamFile,
    pipeline::AlertQueue,
    report::{Alert, LinkKind},
};
use rusqlite::Connection;
use std::path::Path;

pub(super) fn check(conn: &Connection, alerts: &mut AlertQueue) -> Result<(), FileCheckError> {
    let mut stmt = conn.prepare(
        r#"SELECT nodes.file, links.dest FROM nodes JOIN links ON nodes.id = links.source
           WHERE links.type = '"file"' ORDER BY nodes.file, links.dest"#,
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, RoamFile>(0)?, row.get::<_, RoamFile>(1)?))
    })?;
    for row in rows {
        let (source, destination) = row?;
        let source = source.as_ref();
        let destination = destination.as_ref();
        if destination.is_absolute()
            || !source
                .parent()
                .unwrap_or(Path::new("."))
                .join(destination)
                .exists()
        {
            alerts.push_back(Alert {
                kind: LinkKind::File,
                source: source.to_owned(),
                destination: destination.to_string_lossy().into_owned(),
                suggested_fixes: Vec::new(),
            });
        }
    }
    Ok(())
}
