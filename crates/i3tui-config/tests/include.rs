//! `include = [...]`: files read under the config, merged, nested, and
//! issues on the file and line they're in.

use std::path::{Path, PathBuf};

use i3tui_config::{Config, Issue, Lookup};
use toml::Value;

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"))
}

fn write(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).unwrap_or_else(|err| panic!("{err}"));
    }
    std::fs::write(path, text).unwrap_or_else(|err| panic!("{err}"));
}

/// `text` as `trading.toml` in `dir`, loaded.
fn load(dir: &Path, text: &str) -> Config {
    let file = dir.join("trading.toml");
    write(&file, text);
    Config::load(Lookup::new("trading").flag(file.display().to_string()))
}

/// `[components.<id>] key` as written.
fn get(config: &Config, id: &str, key: &str) -> Option<Value> {
    config.section(id)?.get(key).cloned()
}

fn int(config: &Config, id: &str, key: &str) -> Option<i64> {
    get(config, id, key)?.as_integer()
}

fn string(config: &Config, id: &str, key: &str) -> Option<String> {
    Some(get(config, id, key)?.as_str()?.to_owned())
}

fn include_issues(config: &Config) -> Vec<Issue> {
    config
        .issues()
        .into_iter()
        .filter(|issue| issue.key == "include")
        .collect()
}

#[test]
fn includes_read_first_in_order_then_the_file_and_tables_merge_deeply() {
    let dir = folder();
    write(
        &dir.path().join("a.toml"),
        "theme = \"amber\"\n[components.x]\na = 1\nb = 1\nlist = [1, 2]\n[components.x.inner]\non = true\nn = 1\n[components.y]\nv = \"a\"\n",
    );
    write(
        &dir.path().join("b.toml"),
        "[components.x]\nb = 2\nlist = [3]\n[components.x.inner]\nn = 2\n",
    );
    let config = load(
        dir.path(),
        "include = [\"a.toml\", \"${config}/b.toml\"]\ntheme = \"mono\"\n[components.y]\nv = \"main\"\n",
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(int(&config, "x", "a"), Some(1));
    assert_eq!(int(&config, "x", "b"), Some(2));
    // An array replaces, it isn't joined.
    assert_eq!(
        get(&config, "x", "list"),
        Some(Value::Array(vec![Value::Integer(3)]))
    );
    assert_eq!(int(&config, "x.inner", "n"), Some(2));
    assert_eq!(get(&config, "x.inner", "on"), Some(Value::Boolean(true)));
    // The including file wins.
    assert_eq!(string(&config, "y", "v").as_deref(), Some("main"));
    assert_eq!(config.theme().map(i3tui_theme::Theme::name), Some("mono"));
    let files: Vec<PathBuf> = config.files().into_iter().map(Path::to_path_buf).collect();
    assert_eq!(
        files,
        [
            dir.path().join("trading.toml"),
            dir.path().join("a.toml"),
            dir.path().join("b.toml")
        ]
    );
}

#[test]
fn a_glob_reads_in_name_order_and_one_that_matches_nothing_is_fine() {
    let dir = folder();
    let conf = dir.path().join("conf.d");
    write(
        &conf.join("20-b.toml"),
        "[components.order]\nlast = \"b\"\nb = 1\n",
    );
    write(
        &conf.join("10-a.toml"),
        "[components.order]\nlast = \"a\"\na = 1\n",
    );
    write(
        &conf.join(".hidden.toml"),
        "[components.order]\nlast = \"hidden\"\n",
    );
    write(&conf.join("notes.txt"), "not toml at all [[[");
    std::fs::create_dir_all(conf.join("sub.toml")).unwrap_or_else(|err| panic!("{err}"));
    let config = load(
        dir.path(),
        "include = [\"${config}/conf.d/*.toml\", \"${config}/none.d/*.toml\", \"conf.d/*.nope\"]\n",
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(string(&config, "order", "last").as_deref(), Some("b"));
    assert_eq!(int(&config, "order", "a"), Some(1));
    assert_eq!(int(&config, "order", "b"), Some(1));
    assert_eq!(config.files().len(), 3);
}

#[test]
fn includes_nest_and_each_takes_relative_paths_from_its_own_folder() {
    let dir = folder();
    let shared = dir.path().join("shared");
    std::fs::create_dir_all(shared.join("deep/files")).unwrap_or_else(|err| panic!("{err}"));
    write(
        &shared.join("common.toml"),
        "include = [\"deep/more.toml\"]\n[components.x]\nfrom = \"common\"\n",
    );
    write(
        &shared.join("deep/more.toml"),
        "[paths]\nhere = \"files\"\n[components.x]\nfrom = \"more\"\nnested = true\n\
         [services.market]\nrun = \"bin/market\"\n",
    );
    let config = load(dir.path(), "include = [\"shared/common.toml\"]\n");
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(string(&config, "x", "from").as_deref(), Some("common"));
    assert_eq!(get(&config, "x", "nested"), Some(Value::Boolean(true)));
    assert_eq!(
        config.path("here"),
        Some(shared.join("deep/files").as_path())
    );
    assert_eq!(
        config.expand_at("services.market.run", "bin/market"),
        Ok(shared.join("deep/bin/market"))
    );
    // A path set in the main file is still from the main file's folder.
    assert_eq!(config.expand("bin/x"), Ok(dir.path().join("bin/x")));
}

#[test]
fn a_cycle_or_a_file_read_twice_is_an_issue_and_never_hangs() {
    let dir = folder();
    write(
        &dir.path().join("a.toml"),
        "include = [\"b.toml\", \"a.toml\"]\n[components.a]\nv = 1\n",
    );
    write(
        &dir.path().join("b.toml"),
        "include = [\"trading.toml\"]\n[components.b]\nv = 1\n",
    );
    write(&dir.path().join("c.toml"), "[components.c]\nv = 1\n");
    let config = load(
        dir.path(),
        "include = [\"a.toml\", \"c.toml\", \"c.toml\"]\n[components.main]\nv = 1\n",
    );
    let issues = include_issues(&config);
    let file = |name: &str| Some(dir.path().join(name));
    let cycle_in = |name: &str| {
        issues.iter().any(|issue| {
            issue.file == file(name)
                && issue.line == Some(1)
                && issue.why.contains("includes itself")
        })
    };
    assert!(cycle_in("b.toml"), "{issues:?}");
    assert!(cycle_in("a.toml"), "{issues:?}");
    assert!(
        issues
            .iter()
            .any(|issue| issue.file == file("trading.toml") && issue.why.contains("already read")),
        "{issues:?}"
    );
    assert_eq!(issues.len(), 3, "{issues:?}");
    // Everything else still reads.
    for id in ["a", "b", "c", "main"] {
        assert_eq!(int(&config, id, "v"), Some(1), "{id}");
    }
}

#[test]
fn an_issue_in_an_included_file_names_that_file_and_its_line() {
    let dir = folder();
    let inc = dir.path().join("inc/extra.toml");
    write(
        &inc,
        "# extra\n\nbogus = 1\n[paths]\nlogs = \"${i3tui_nope}/logs\"\ngone = \"not-here\"\n",
    );
    write(
        &dir.path().join("inc/broken.toml"),
        "[components.x]\nok = 1\nnope =\n",
    );
    let config = load(
        dir.path(),
        "include = [\"inc/extra.toml\", \"inc/broken.toml\", \"inc/missing.toml\"]\n",
    );
    let issues = config.issues();
    let on = |key: &str| {
        issues
            .iter()
            .find(|issue| issue.key == key)
            .unwrap_or_else(|| panic!("no {key}: {issues:?}"))
    };
    assert_eq!(on("bogus").file.as_deref(), Some(inc.as_path()));
    assert_eq!(on("bogus").line, Some(3));
    assert_eq!(on("paths.logs").file.as_deref(), Some(inc.as_path()));
    assert_eq!(on("paths.logs").line, Some(5));
    // Relative to the included file's folder.
    assert!(
        on("paths.gone")
            .why
            .contains(&dir.path().join("inc/not-here").display().to_string()),
        "{issues:?}"
    );
    let broken = issues
        .iter()
        .find(|issue| issue.why.contains("doesn't parse"))
        .unwrap_or_else(|| panic!("{issues:?}"));
    assert_eq!(broken.file, Some(dir.path().join("inc/broken.toml")));
    assert_eq!(broken.line, Some(3));
    let missing = on("include");
    assert_eq!(missing.file, Some(dir.path().join("trading.toml")));
    assert!(
        missing.why.contains("missing.toml: the file isn't there"),
        "{missing}"
    );
    assert_eq!(config.section("x"), None);
}

#[cfg(unix)]
#[test]
fn a_pipe_as_an_include_is_refused_not_waited_on() {
    let dir = folder();
    let pipe = dir.path().join("pipe.toml");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let config = load(
        dir.path(),
        "include = [\"pipe.toml\", \"*.toml\"]\ntheme = \"mono\"\n",
    );
    let issues = include_issues(&config);
    assert!(
        issues.iter().any(|issue| issue.why.contains("not a file")),
        "{issues:?}"
    );
    assert_eq!(config.theme().map(i3tui_theme::Theme::name), Some("mono"));
}

#[test]
fn a_reload_reads_the_included_files_again() {
    let dir = folder();
    let inc = dir.path().join("common.toml");
    write(&inc, "[components.x]\nv = 1\n");
    let config = load(dir.path(), "include = [\"common.toml\"]\n");
    assert_eq!(int(&config, "x", "v"), Some(1));
    write(&inc, "[components.x]\nv = 2\n");
    let again = config.reloaded();
    assert_eq!(int(&again, "x", "v"), Some(2));
    assert_ne!(again, config);
}

#[test]
fn an_include_path_takes_refs_and_fallbacks() {
    let dir = folder();
    write(&dir.path().join("extra/a.toml"), "[components.a]\nv = 1\n");
    write(&dir.path().join("own/b.toml"), "[components.b]\nv = 1\n");
    let config = load(
        dir.path(),
        "include = [\"${I3TUI_NO_SUCH_DIR:-${config}/extra}/a.toml\", \"${own}/b.toml\"]\n\
         [paths]\nown = \"${config}/own\"\n",
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(int(&config, "a", "v"), Some(1));
    assert_eq!(int(&config, "b", "v"), Some(1));
    let config = load(dir.path(), "include = [\"${i3tui_nope}/a.toml\", 3]\n");
    let issues = include_issues(&config);
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(
        issues[0].why.contains("$i3tui_nope isn't set"),
        "{issues:?}"
    );
}

#[test]
fn a_reload_of_a_half_written_include_keeps_the_config_read_before() {
    let dir = folder();
    let inc = dir.path().join("common.toml");
    write(&inc, "[components.x]\nv = 1\n");
    let config = load(dir.path(), "include = [\"common.toml\"]\n");
    write(&inc, "[components.x]\nv = ");
    let half = config.reloaded();
    assert_eq!(int(&half, "x", "v"), Some(1));
    assert!(
        half.issues()
            .iter()
            .any(|issue| issue.why.contains("read before is kept")),
        "{:?}",
        half.issues()
    );
}
