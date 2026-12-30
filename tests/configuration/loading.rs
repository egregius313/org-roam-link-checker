use crate::support::fixtures::Fixture;
use clap::Parser;
use link_checker::configuration::{Ignore, cli::Args, load_configuration};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[test]
fn loading_preserves_config_and_applies_cli_overrides() {
    let f = Fixture::new();
    let path = f.root.join("config.yml");
    for configured_markdown in [false, true] {
        fs::write(&path, format!(
            "ignored_paths: [optional.org]\nallow-ids-from: [notes, shared]\nmd-roam: {configured_markdown}\n"
        )).unwrap();
        for cli_markdown in [false, true] {
            for override_directories in [false, true] {
                let mut argv = vec!["link-checker", "--config", path.to_str().unwrap()];
                if cli_markdown {
                    argv.push("--md-roam");
                }
                if override_directories {
                    argv.extend(["--allow-ids-from", "replacement", "other"]);
                }
                let args = Args::try_parse_from(argv).unwrap();
                let config = load_configuration(&args);
                let expected = if override_directories {
                    vec!["replacement", "other"]
                } else {
                    vec!["notes", "shared"]
                };
                assert_eq!(
                    config.allow_ids_from,
                    expected.into_iter().map(PathBuf::from).collect::<Vec<_>>()
                );
                assert_eq!(config.md_roam, configured_markdown || cli_markdown);
                assert!(config.exclude(Path::new("optional.org")));
            }
        }
    }
}

#[test]
fn missing_or_invalid_config_still_applies_cli_options() {
    let f = Fixture::new();
    let path = f.root.join("selected.yml");
    for contents in [None, Some("allow-ids-from: [")] {
        if let Some(contents) = contents {
            fs::write(&path, contents).unwrap();
        }
        let args = Args::try_parse_from([
            "link-checker",
            "--config",
            path.to_str().unwrap(),
            "--md-roam",
            "--allow-ids-from",
            "notes",
        ])
        .unwrap();
        let config = load_configuration(&args);
        assert_eq!(config.allow_ids_from, vec![PathBuf::from("notes")]);
        assert!(config.md_roam);
        assert!(!config.exclude(Path::new("optional.org")));
    }
}

#[test]
fn markdown_flag_uses_hyphenated_spelling_and_defaults_off() {
    assert!(!Args::try_parse_from(["link-checker"]).unwrap().md_roam);
    assert!(
        Args::try_parse_from(["link-checker", "--md-roam"])
            .unwrap()
            .md_roam
    );
    assert!(Args::try_parse_from(["link-checker", "--md_roam"]).is_err());
}
