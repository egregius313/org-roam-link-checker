use link_checker::{checker, configuration::Config};
use rusqlite::{Connection, params};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture {
    root: PathBuf,
    conn: Connection,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "external-ids-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("external")).unwrap();
        let conn = Connection::open(root.join("roam.db")).unwrap();
        conn.execute_batch("CREATE TABLE nodes (id TEXT, file TEXT); CREATE TABLE links (source TEXT, dest TEXT, type TEXT);").unwrap();
        conn.execute(
            "INSERT INTO nodes VALUES ('\"source\"', ?1)",
            [format!("\"{}\"", root.join("source.org").display())],
        )
        .unwrap();
        Self { root, conn }
    }
    fn file(&self, path: &str, content: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fn id(&self, id: &str) {
        self.conn
            .execute(
                "INSERT INTO links VALUES ('\"source\"', ?1, '\"id\"')",
                params![format!("\"{id}\"")],
            )
            .unwrap();
    }
    fn config(&self, markdown: bool) -> Config {
        let mut config = Config::default();
        config.allow_ids_from = vec![self.root.join("external")];
        config.md_roam = markdown;
        config
    }
    fn missing(&self, config: &Config) -> Vec<String> {
        checker::check(&self.conn, config, true)
            .unwrap()
            .failed_links
            .into_iter()
            .map(|link| serde_json::from_str(&link.destination).unwrap())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn external_id_policy_is_loaded_once_only_when_needed() {
    use link_checker::configuration::Ignore;
    use std::{cell::Cell, collections::HashSet, path::Path};
    struct Policy(Cell<usize>);
    impl Ignore for Policy {
        fn exclude(&self, _: &Path) -> bool {
            false
        }
        fn external_ids(&self) -> anyhow::Result<HashSet<String>> {
            self.0.set(self.0.get() + 1);
            Ok(HashSet::from(["ONE".into(), "two".into()]))
        }
    }
    let f = Fixture::new();
    let policy = Policy(Cell::new(0));
    assert!(
        checker::check(&f.conn, &policy, false)
            .unwrap()
            .failed_links
            .is_empty()
    );
    assert_eq!(policy.0.get(), 0);
    for id in ["one", "one", "two"] {
        f.id(id);
    }
    assert!(
        checker::check(&f.conn, &policy, false)
            .unwrap()
            .failed_links
            .is_empty()
    );
    assert_eq!(policy.0.get(), 1);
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

#[test]
fn org_ids_must_be_exact_properties_and_search_is_recursive_case_insensitive() {
    let f = Fixture::new();
    f.file("external/sub/file.org", "\u{feff}:PROPERTIES:\n  :id: MiXeD\n:ID: prefix-extra\n:ID: a.b+[c]\n:END:\nMention body-only\n:ID: outside\n:ID: after-end\n* Heading\n:PROPERTIES:\n:ID: heading-id\n:END:\n");
    for id in [
        "mixed",
        "MIXED",
        "a.b+[c]",
        "heading-id",
        "prefix",
        "body-only",
        "outside",
        "after-end",
    ] {
        f.id(id);
    }
    assert_eq!(
        f.missing(&f.config(false)),
        vec!["after-end", "body-only", "outside", "prefix"]
    );
    assert_eq!(f.missing(&Config::default()).len(), 8);
}

#[test]
fn org_literal_blocks_do_not_define_ids() {
    let f = Fixture::new();
    let mut content = String::from(":PROPERTIES:\n:ID: file\n:END:\n");
    for kind in ["example", "src", "export", "comment"] {
        content.push_str(&format!(
            "#+BeGiN_{kind} text\n:PROPERTIES:\n:ID: {kind}-only\n:END:\n#+end_quote\n#+end_{kind} not-a-terminator\n* Fake heading\n:PROPERTIES:\n:ID: {kind}-heading\n:END:\n#+EnD_{kind}\n"
        ));
        f.id(&format!("{kind}-only"));
        f.id(&format!("{kind}-heading"));
    }
    content.push_str("* Real heading\n:PROPERTIES:\n:ID: real\n:END:\n");
    f.file("external/blocks.org", &content);
    f.id("file");
    f.id("real");
    assert_eq!(
        f.missing(&f.config(false)),
        vec![
            "comment-heading",
            "comment-only",
            "example-heading",
            "example-only",
            "export-heading",
            "export-only",
            "src-heading",
            "src-only",
        ]
    );
}

#[test]
fn org_drawers_require_valid_placement_and_complete_properties() {
    use link_checker::configuration::Ignore;
    for (content, expected) in [
        ("\n# comment\n:PROPERTIES:\n:ID: good\n:END:\n", true),
        ("* Heading\n  :properties:\n  :id: good\n  :end:\n", true),
        (
            ":PROPERTIES:\n:ID: good\n:header-args:python: :session foo\n:END:\n",
            true,
        ),
        (
            ":PROPERTIES:\n:header-args:python:\t:session foo\n:ID: good\n:END:\n",
            true,
        ),
        (
            ":PROPERTIES:\n:header-args:python:\n:EMPTY:\n:ID: good\n:END:\n",
            true,
        ),
        (
            "* Heading\nSCHEDULED: <2026-12-29 Tue> DEADLINE: <2026-12-30 Wed>\n:PROPERTIES:\n:ID: good\n:END:\n",
            true,
        ),
        (
            "* Heading\r\n\t:PROPERTIES:\r\n\t:ID:\tgood\r\n\t:END:\r\n",
            true,
        ),
        (
            "#+begin_example_extra\n* Heading\n:PROPERTIES:\n:ID: good\n:END:\n",
            true,
        ),
        (
            "* Heading\nCLOSED: [2026-12-29 Tue 12:00]\n:PROPERTIES:\n:ID: good\n:END:\n",
            true,
        ),
        ("#+title: Title\n:PROPERTIES:\n:ID: bad\n:END:\n", false),
        (
            "* Heading\n# comment\n:PROPERTIES:\n:ID: bad\n:END:\n",
            false,
        ),
        ("  * Not a heading\n:PROPERTIES:\n:ID: bad\n:END:\n", false),
        (
            "* Heading\n:PROPERTIES:\n:ID: bad\n:invalid key: value\n:END:\n",
            false,
        ),
        (
            ":PROPERTIES:\n:ID: bad\n:header-args:python value\n:END:\n",
            false,
        ),
        (":PROPERTIES:\n:ID: bad\n:: value\n:END:\n", false),
        ("Body\n:PROPERTIES:\n:ID: bad\n:END:\n", false),
        ("* Heading\n\n:PROPERTIES:\n:ID: bad\n:END:\n", false),
        ("* Heading\n:PROPERTIES:\n:ID: bad\n", false),
        (
            "* Heading\n:PROPERTIES:\n:ID: bad\nnot a property\n:END:\n",
            false,
        ),
        ("* Heading\n:PROPERTIES:\n:ID: bad\n\n:END:\n", false),
        (
            "* Heading\n:PROPERTIES:\n:ID: bad\n* Next\n:PROPERTIES:\n:ID: good\n:END:\n",
            true,
        ),
        (
            "#+begin_example\n#+end_src\n* Fake\n:PROPERTIES:\n:ID: bad\n:END:\n",
            false,
        ),
    ] {
        let f = Fixture::new();
        f.file("external/note.org", content);
        let ids = f.config(false).external_ids().unwrap();
        assert_eq!(ids.contains("good"), expected, "{content:?}");
        assert!(!ids.contains("bad"), "{content:?}");
    }
}

#[test]
fn markdown_requires_opt_in_and_top_level_yaml_frontmatter_id() {
    let f = Fixture::new();
    f.file(
        "external/good.md",
        "\u{feff}---\r\nid: 'MaRkDoWn'\r\ntitle: Note\r\n---\r\n",
    );
    f.file("external/body.md", "A note\n---\nid: body\n---\n");
    f.file("external/nested.md", "---\nmetadata:\n  id: nested\n---\n");
    f.file("external/unclosed.md", "---\nid: unclosed\n");
    f.file("external/bad.md", "---\nid: [invalid\n---\n");
    f.file("external/extra.md", "---\nid: prefix-extra\n...\n");
    for id in [
        "markdown", "body", "nested", "unclosed", "invalid", "prefix",
    ] {
        f.id(id);
    }
    assert_eq!(f.missing(&f.config(false)).len(), 6);
    assert_eq!(
        f.missing(&f.config(true)),
        vec!["body", "invalid", "nested", "prefix", "unclosed"]
    );
}

#[test]
fn markdown_ids_preserve_yaml_string_types() {
    let f = Fixture::new();
    for (name, yaml) in [
        ("number", "id: 42"),
        ("boolean", "id: true"),
        ("null", "id: null"),
        ("sequence", "id: [sequence]"),
        ("mapping", "id: {nested: mapping}"),
        ("empty", "id: '   '"),
        ("quoted", "id: '123'"),
        ("no", "id: no"),
        ("off", "id: off"),
    ] {
        f.file(
            &format!("external/{name}.md"),
            &format!("---\n{yaml}\n---\n"),
        );
    }
    for id in [
        "42", "true", "null", "sequence", "mapping", "123", "no", "off",
    ] {
        f.id(id);
    }
    assert_eq!(
        f.missing(&f.config(true)),
        vec!["42", "mapping", "null", "sequence", "true"]
    );
}

#[test]
fn search_honors_hidden_and_ignore_files_and_rejects_bad_roots() {
    let f = Fixture::new();
    f.file("external/.ignore", "ignored.org\n");
    f.file(
        "external/ignored.org",
        ":PROPERTIES:\n:ID: ignored\n:END:\n",
    );
    f.file("external/.hidden.org", ":PROPERTIES:\n:ID: hidden\n:END:\n");
    f.id("ignored");
    f.id("hidden");
    assert_eq!(f.missing(&f.config(false)), vec!["hidden", "ignored"]);
    let mut config = f.config(false);
    config.allow_ids_from.push(f.root.join("nonexistent"));
    assert!(
        checker::check(&f.conn, &config, false)
            .unwrap_err()
            .to_string()
            .contains("not a directory")
    );
}

fn run(f: &Fixture, flags: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_link-checker"))
        .current_dir(&f.root)
        .arg("--roam-db")
        .arg(f.root.join("roam.db"))
        .arg("--json")
        .args(flags)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn cli_supports_multiple_and_repeated_roots_config_override_and_markdown() {
    let f = Fixture::new();
    f.file("external/one.org", ":PROPERTIES:\n:ID: one\n:END:\n");
    f.file("other/two.org", ":PROPERTIES:\n:ID: two\n:END:\n");
    f.file("other/three.md", "---\nid: three\n---\n");
    f.file(".link_checker.yml", "allow-ids-from: external\n");
    for id in ["one", "two", "three"] {
        f.id(id);
    }
    let config_only = run(&f, &[]);
    assert_eq!(config_only["failedLinks"].as_array().unwrap().len(), 2);
    let repeated = run(
        &f,
        &[
            "--allow-ids-from",
            "external",
            "--allow-ids-from",
            "other",
            "--md-roam",
        ],
    );
    assert_eq!(repeated["failedLinks"], serde_json::json!([]));
    let multiple = run(&f, &["--allow-ids-from", "external", "other", "--md-roam"]);
    assert_eq!(multiple, repeated);
    let overridden = run(&f, &["--allow-ids-from", "other", "--md-roam"]);
    assert_eq!(overridden["failedLinks"].as_array().unwrap().len(), 1);
    assert_eq!(overridden["failedLinks"][0]["destination"], "\"one\"");
}
