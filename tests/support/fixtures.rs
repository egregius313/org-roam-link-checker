use link_checker::{configuration::Config, pipeline, report::Report};
use rusqlite::{Connection, params};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);
pub(crate) struct Fixture {
    pub(crate) root: PathBuf,
    pub(crate) conn: Connection,
}
impl Fixture {
    pub(crate) fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "link-checker-integration-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("notes")).unwrap();
        let conn = Connection::open(root.join("roam.db")).unwrap();
        conn.execute_batch("CREATE TABLE nodes (id TEXT, file TEXT); CREATE TABLE links (source TEXT, dest TEXT, type TEXT);").unwrap();
        let fixture = Self { root, conn };
        fixture.node("source", "notes/source.org");
        fixture
    }
    pub(crate) fn node(&self, id: &str, file: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        self.conn
            .execute(
                "INSERT INTO nodes VALUES (?1, ?2)",
                params![format!("\"{id}\""), format!("\"{}\"", path.display())],
            )
            .unwrap();
    }
    pub(crate) fn link(&self, kind: &str, destination: &str) {
        self.conn
            .execute(
                "INSERT INTO links VALUES ('\"source\"', ?1, ?2)",
                params![format!("\"{destination}\""), format!("\"{kind}\"")],
            )
            .unwrap();
    }
    pub(crate) fn report(&self, suggest: bool) -> Report {
        pipeline::check(&self.conn, &Config::default(), suggest).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(crate) fn cli(db: &Path, flags: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_link-checker"))
        .arg("--roam-db")
        .arg(db)
        .args(flags)
        .output()
        .unwrap()
}
