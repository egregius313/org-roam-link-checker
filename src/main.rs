use anyhow::ensure;
use clap::Parser;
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

/// Helper script to find potentially broken links and missing ids
#[derive(Parser)]
struct Args {
    /// Path to the org-roam database
    #[arg(long = "roam-db")]
    org_roam_db: Option<PathBuf>,

    /// Output a JSON object instead of human-readable messages
    #[arg(long)]
    json: bool,

    /// Include read-only suggestions for failed links
    #[arg(long)]
    suggest_fixes: bool,

    /// Directories containing external IDs (repeatable; overrides configuration)
    #[arg(long, num_args = 1..)]
    allow_ids_from: Vec<PathBuf>,

    /// Also search Markdown YAML frontmatter for external IDs
    #[arg(long)]
    md_roam: bool,

    /// Path to the configuration file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let Args {
        config,
        org_roam_db,
        json,
        suggest_fixes,
        allow_ids_from,
        md_roam,
    } = Args::parse();

    let mut config = {
        use link_checker::configuration::{Config, find_config_file};
        config
            .or_else(find_config_file)
            .and_then(|path| Config::from_file(path).ok())
            .unwrap_or_default()
    };

    if !allow_ids_from.is_empty() {
        config.allow_ids_from = allow_ids_from;
    }
    config.md_roam |= md_roam;

    let db_path = match org_roam_db {
        Some(path) => path,
        None => resolve_org_roam_db_path()?,
    };

    let conn = rusqlite::Connection::open(db_path)?;

    let report = link_checker::checker::check(&conn, &config, suggest_fixes)?;
    if json {
        serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
        println!();
    } else {
        for link in &report.failed_links {
            match link.kind {
                link_checker::checker::LinkKind::File => println!(
                    "Broken link: {} -> {}",
                    link.source.display(),
                    link.destination
                ),
                link_checker::checker::LinkKind::Id => println!(
                    "File {} has unknown id {}",
                    link.source.display(),
                    link.destination
                ),
            }
            for fix in &link.suggested_fixes {
                println!("  Suggestion: {}", fix.0.message());
                let details = serde_json::to_value(fix)?;
                if let Some(path) = details.get("path").and_then(serde_json::Value::as_str) {
                    println!("    {path}");
                }
                if let Some(path) = details
                    .get("relativePath")
                    .and_then(serde_json::Value::as_str)
                {
                    println!("    Relative path: {path}");
                }
            }
        }
    }
    if report.has_broken_files() {
        std::process::exit(1);
    }
    Ok(())
}
