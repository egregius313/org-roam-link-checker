use anyhow::ensure;
use clap::Parser;
use link_checker::RoamFile;
use std::env::{home_dir, var_os};
use std::path::PathBuf;

pub fn resolve_org_roam_db_path() -> anyhow::Result<PathBuf> {
    let xdg_config = var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    resolve_org_roam_db_path_in(home_dir(), xdg_config)
}

fn resolve_org_roam_db_path_in(
    home: Option<PathBuf>,
    xdg_config: Option<PathBuf>,
) -> anyhow::Result<PathBuf> {
    let mut emacs_dirs = Vec::new();
    if let Some(home) = home {
        emacs_dirs.push(home.join(".emacs.d"));
        emacs_dirs.push(home.join(".config").join("emacs"));
    }
    if let Some(xdg_config) = xdg_config {
        emacs_dirs.push(xdg_config.join("emacs"));
    }

    let candidates: Vec<_> = emacs_dirs
        .into_iter()
        .map(|dir| dir.join(".local/cache/org-roam.db"))
        .collect();
    ensure!(
        !candidates.is_empty(),
        "Org-roam database not found; checked: no locations (home and XDG_CONFIG_HOME unavailable)"
    );
    candidates
        .iter()
        .find(|path| path.exists())
        .cloned()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Org-roam database not found; checked: {}",
                candidates
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "link-checker-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn create_db(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative).join(".local/cache/org-roam.db");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn searches_all_locations_in_order() {
        let dir = TestDir::new();
        let home = dir.0.join("home");
        let xdg = dir.0.join("xdg");
        let resolve = || resolve_org_roam_db_path_in(Some(home.clone()), Some(xdg.clone()));

        assert!(resolve().is_err());
        let xdg_db = dir.create_db("xdg/emacs");
        assert_eq!(resolve().unwrap(), xdg_db);
        let config_db = dir.create_db("home/.config/emacs");
        assert_eq!(resolve().unwrap(), config_db);
        let legacy_db = dir.create_db("home/.emacs.d");
        assert_eq!(resolve().unwrap(), legacy_db);
        assert_eq!(
            resolve_org_roam_db_path_in(None, Some(xdg)).unwrap(),
            xdg_db
        );
        assert!(resolve_org_roam_db_path_in(None, None).is_err());
    }
}

struct Reference {
    source: PathBuf,
    referenced: PathBuf,
}

impl Reference {
    fn verify(&self, ignore: &link_checker::ignore_file::Ignore) -> bool {
        if ignore.exclude(&self.referenced) {
            return true;
        }
        if self.referenced.is_absolute() {
            return false;
        }
        let joined = self
            .source
            .parent()
            .expect("Should be within repository")
            .join(self.referenced.clone());
        joined.exists()
    }
}

fn get_references(conn: &rusqlite::Connection) -> anyhow::Result<Vec<Reference>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT nodes.file, links.dest
        FROM nodes JOIN links
        WHERE links.type = '"file"' AND nodes.id = links.source
    "#,
    )?;

    let references = stmt
        .query_map([], |row| {
            let source = row.get::<_, RoamFile>(0)?.as_ref().to_owned();
            let referenced = row.get::<_, RoamFile>(1)?.as_ref().to_owned();
            Ok(Reference { source, referenced })
        })?
        .collect::<Result<_, _>>()?;

    Ok(references)
}

struct MissingId {
    source: PathBuf,
    ref_id: String,
}

fn external_ids(conn: &rusqlite::Connection) -> anyhow::Result<Vec<MissingId>> {
    let mut stmt = conn.prepare(
        r#"
        SELECT nodes.file, links.dest as ref_id
        FROM links JOIN nodes ON nodes.id = links.source
        WHERE type = '"id"' AND dest NOT IN (SELECT id FROM nodes)
    "#,
    )?;

    let ids = stmt
        .query_map([], |row| {
            let source = row.get::<_, RoamFile>(0)?.as_ref().to_owned();
            let ref_id = row.get(1)?;
            Ok(MissingId { source, ref_id })
        })?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Helper script to find potentially broken links and missing ids
#[derive(Parser)]
struct Args {
    /// Path to the org-roam database
    #[arg(long = "roam-db")]
    org_roam_db: Option<PathBuf>,

    /// Path to the ignore file
    #[arg(short, long)]
    ignore_file_path: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let Args {
        ignore_file_path,
        org_roam_db,
    } = Args::parse();

    let ignore = {
        use link_checker::ignore_file::{Ignore, find_ignore_file};
        ignore_file_path
            .or_else(|| find_ignore_file())
            .and_then(|path| Ignore::from_file(path).ok())
            .unwrap_or_default()
    };

    let db_path = match org_roam_db {
        Some(path) => path,
        None => resolve_org_roam_db_path()?,
    };

    let conn = rusqlite::Connection::open(db_path)?;

    let references = get_references(&conn)?;

    let mut failed = false;
    for reference in references {
        if !reference.verify(&ignore) {
            println!(
                "Broken link: {} -> {}",
                reference.source.display(),
                reference.referenced.display()
            );
            failed = true;
        }
    }

    for MissingId { source, ref_id } in external_ids(&conn)? {
        println!("File {} has unknown id {}", source.display(), ref_id);
    }

    if failed {
        std::process::exit(1);
    }
    Ok(())
}
