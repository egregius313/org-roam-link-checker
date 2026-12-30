use clap::Parser;
use link_checker::{configuration::cli::Args, roam_db::resolve_org_roam_db_path};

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

    let report = link_checker::pipeline::check(&conn, &config, suggest_fixes)?;
    if json {
        serde_json::to_writer_pretty(std::io::stdout().lock(), &report)?;
        println!();
    } else {
        for link in &report.failed_links {
            match link.kind {
                link_checker::report::LinkKind::File => println!(
                    "Broken link: {} -> {}",
                    link.source.display(),
                    link.destination
                ),
                link_checker::report::LinkKind::Id => println!(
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
