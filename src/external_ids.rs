//! Index externally defined IDs once, without spawning fd/rg for every missing ID.
use anyhow::{Context, ensure};
use ignore::WalkBuilder;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub(crate) fn load(directories: &[PathBuf], md_roam: bool) -> anyhow::Result<HashSet<String>> {
    let mut ids = HashSet::new();
    let mut visited = HashSet::new();
    for directory in directories {
        ensure!(
            directory.is_dir(),
            "External ID directory is not a directory: {}",
            directory.display()
        );
        // Match fd's default policy: honor ignore files, skip hidden entries,
        // and don't follow directory symlinks.
        for entry in WalkBuilder::new(directory).build() {
            let entry = entry
                .with_context(|| format!("Searching external IDs in {}", directory.display()))?;
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let path = entry.path();
            let org = path.extension().is_some_and(|ext| ext == "org");
            let markdown = md_roam && path.extension().is_some_and(|ext| ext == "md");
            if !org && !markdown {
                continue;
            }
            let canonical = path
                .canonicalize()
                .with_context(|| format!("Resolving {}", path.display()))?;
            if !visited.insert(canonical) {
                continue;
            }
            let content = fs::read_to_string(path)
                .with_context(|| format!("Reading external IDs from {}", path.display()))?;
            if org {
                org_ids(&content, &mut ids);
            } else {
                markdown_id(&content, &mut ids);
            }
        }
    }
    Ok(ids)
}

fn org_ids(content: &str, ids: &mut HashSet<String>) {
    let mut in_properties = false;
    for line in content.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.eq_ignore_ascii_case(":PROPERTIES:") {
            in_properties = true;
        } else if line.eq_ignore_ascii_case(":END:") {
            in_properties = false;
        } else if in_properties && let Some((key, value)) = line.split_once(char::is_whitespace) {
            let value = value.trim();
            if key.eq_ignore_ascii_case(":ID:") && !value.is_empty() {
                ids.insert(value.to_lowercase());
            }
        }
    }
}

fn markdown_id(content: &str, ids: &mut HashSet<String>) {
    let mut lines = content.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim) != Some("---") {
        return;
    }
    let mut yaml = String::new();
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            // Malformed frontmatter or non-string IDs do not authorize a link.
            // Keep YAML 1.2 strings such as `no` and `off` as string IDs.
            let mut options = serde_saphyr::Options::default();
            options.strict_booleans = true;
            if let Ok(serde_json::Value::Object(mapping)) =
                serde_saphyr::from_str_with_options::<serde_json::Value>(&yaml, options)
                && let Some(serde_json::Value::String(id)) = mapping.get("id")
                && !id.trim().is_empty()
            {
                ids.insert(id.trim().to_lowercase());
            }
            return;
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
}
