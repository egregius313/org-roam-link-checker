use crate::support::fixtures::*;
use link_checker::configuration::{Config, Ignore};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[test]
fn configuration_exposes_exact_path_ignore_policy() {
    let f = Fixture::new();
    let config_path = f.root.join("config.yml");
    fs::write(
        &config_path,
        "ignored_paths:\n  - optional.org\n  - assets\n",
    )
    .unwrap();
    let config = Config::from_file(&config_path).unwrap();
    assert!(config.exclude(Path::new("optional.org")));
    assert!(!config.exclude(Path::new("../optional.org")));
    assert!(!config.exclude(Path::new("assets/optional.org")));
    assert!(!Config::default().exclude(Path::new("optional.org")));
    fs::write(&config_path, "ignored_paths: [").unwrap();
    assert!(Config::from_file(&config_path).is_err());
}

#[test]
fn configuration_accepts_scalar_list_and_optional_defaults() {
    let scalar: Config = serde_saphyr::from_str("allow-ids-from: notes").unwrap();
    assert_eq!(scalar.allow_ids_from, vec![PathBuf::from("notes")]);
    assert!(!scalar.md_roam);
    let list: Config =
        serde_saphyr::from_str("allow-ids-from: [notes, ../shared]\nmd_roam: true").unwrap();
    assert_eq!(
        list.allow_ids_from,
        vec![PathBuf::from("notes"), PathBuf::from("../shared")]
    );
    assert!(list.md_roam);
    let aliases: Config = serde_saphyr::from_str("allow_ids_from: []\nmd-roam: true").unwrap();
    assert!(aliases.allow_ids_from.is_empty());
    assert!(aliases.md_roam);
    assert!(serde_saphyr::from_str::<Config>("allow-ids-from: 42").is_err());
}
