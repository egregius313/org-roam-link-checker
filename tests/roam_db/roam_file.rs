use link_checker::RoamFile;
use rusqlite::Connection;

#[test]
fn sql_binding_preserves_quoted_paths_and_round_trips() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE nodes (file TEXT NOT NULL)")
        .unwrap();

    for path in ["/notes/example.org", "/notes/日本語 note.org"] {
        let file = RoamFile::try_new(path).unwrap();
        conn.execute("INSERT INTO nodes (file) VALUES (?1)", [&file])
            .unwrap();

        let (stored, restored): (String, RoamFile) = conn
            .query_row(
                "SELECT file, file FROM nodes WHERE rowid = last_insert_rowid()",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(stored, format!("\"{path}\""));
        assert_eq!(restored, file);
    }
}
