//! Index externally defined IDs once, without spawning fd/rg for every missing ID.
use crate::errors::ExternalIdError;
use ignore::WalkBuilder;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub(crate) fn load(
    directories: &[PathBuf],
    md_roam: bool,
) -> Result<HashSet<String>, ExternalIdError> {
    let mut ids = HashSet::new();
    let mut visited = HashSet::new();
    for directory in directories {
        if !directory.is_dir() {
            return Err(ExternalIdError::InvalidRoot {
                path: directory.clone(),
            });
        }
        // Match fd's default policy: honor ignore files, skip hidden entries,
        // and don't follow directory symlinks.
        for entry in WalkBuilder::new(directory).build() {
            let entry = entry.map_err(|source| (directory.clone(), source))?;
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
                .map_err(|source| ExternalIdError::Resolve {
                    path: path.to_owned(),
                    source,
                })?;
            if !visited.insert(canonical) {
                continue;
            }
            let content = fs::read_to_string(path).map_err(|source| ExternalIdError::Read {
                path: path.to_owned(),
                source,
            })?;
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
    #[derive(Clone, Copy)]
    enum Position {
        FileStart,
        Heading,
        AfterPlanning,
        Body,
    }

    let mut position = Position::FileStart;
    let mut literal_block = None;
    let mut lines = content.trim_start_matches('\u{feff}').lines().peekable();
    while let Some(raw) = lines.next() {
        let line = raw.trim_matches([' ', '\t']);
        if let Some(kind) = literal_block {
            if org_block_marker(line, "end").is_some_and(|end| end.eq_ignore_ascii_case(kind)) {
                literal_block = None;
            }
            continue;
        }
        if let Some(kind) = org_block_marker(line, "begin")
            && ["example", "src", "export", "comment"]
                .iter()
                .any(|literal| kind.eq_ignore_ascii_case(literal))
        {
            literal_block = Some(kind);
            position = Position::Body;
            continue;
        }
        // Org headings start in column zero, unlike indented drawer markers.
        if raw.starts_with('*') && raw.trim_start_matches('*').starts_with(' ') {
            position = Position::Heading;
            continue;
        }
        if matches!(position, Position::FileStart)
            && (line.is_empty() || line == "#" || line.starts_with("# ") || line.starts_with("#\t"))
        {
            continue;
        }
        if matches!(position, Position::Heading) && org_planning_line(line) {
            position = Position::AfterPlanning;
            continue;
        }
        if !matches!(position, Position::Body) && line.eq_ignore_ascii_case(":PROPERTIES:") {
            // Commit only a fully closed drawer of node properties. Leave an
            // invalid line unconsumed so a following heading can start afresh.
            let mut pending = Vec::new();
            while let Some(next) = lines.peek() {
                let next = next.trim_matches([' ', '\t']);
                if next.eq_ignore_ascii_case(":END:") {
                    lines.next();
                    ids.extend(pending);
                    break;
                }
                let Some((key, value)) = org_property(next) else {
                    break;
                };
                if key.eq_ignore_ascii_case("ID") && !value.is_empty() {
                    pending.push(value.to_lowercase());
                }
                lines.next();
            }
        }
        position = Position::Body;
    }
}

fn org_block_marker<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let mut tokens = line.split_ascii_whitespace();
    let token = tokens.next()?;
    let (prefix, kind) = token.strip_prefix("#+")?.split_once('_')?;
    (prefix.eq_ignore_ascii_case(marker)
        && !kind.is_empty()
        && (marker != "end" || tokens.next().is_none()))
    .then_some(kind)
}

fn org_property(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once([' ', '\t']).unwrap_or((line, ""));
    let key = name.strip_prefix(':')?.strip_suffix(':')?;
    if key.is_empty() || key.chars().any(char::is_whitespace) {
        return None;
    }
    Some((key, value.trim_matches([' ', '\t'])))
}

fn org_planning_line(mut line: &str) -> bool {
    let mut found = false;
    while !line.is_empty() {
        let Some(rest) = ["SCHEDULED:", "DEADLINE:", "CLOSED:"]
            .iter()
            .find_map(|keyword| line.strip_prefix(keyword))
        else {
            return false;
        };
        let rest = rest.trim_start_matches([' ', '\t']);
        let close = match rest.as_bytes().first() {
            Some(b'<') => '>',
            Some(b'[') => ']',
            _ => return false,
        };
        let Some((_, rest)) = rest.split_once(close) else {
            return false;
        };
        line = rest.trim_start_matches([' ', '\t']);
        found = true;
    }
    found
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
