use clap::Parser;
use std::path::PathBuf;

/// Helper script to find potentially broken links and missing ids
#[derive(Parser)]
pub struct Args {
    /// Path to the org-roam database
    #[arg(long = "roam-db")]
    pub org_roam_db: Option<PathBuf>,

    /// Output a JSON object instead of human-readable messages
    #[arg(long)]
    pub json: bool,

    /// Include read-only suggestions for failed links
    #[arg(long)]
    pub suggest_fixes: bool,

    /// Directories containing external IDs (repeatable; overrides configuration)
    #[arg(long, num_args = 1..)]
    pub allow_ids_from: Vec<PathBuf>,

    /// Also search Markdown YAML frontmatter for external IDs
    #[arg(long = "md-roam")]
    pub md_roam: bool,

    /// Path to the configuration file
    #[arg(short, long)]
    pub config: Option<PathBuf>,
}
