//! A config file read with `Config::load_file`: its includes put in, and
//! each line it does not use named by the file and line it is on.

use std::path::{Path, PathBuf};

use i3tui_core::config::{Bin, Config};

/// A folder of its own for a test, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("i3tui-config-file-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    dir
}

fn write(path: &Path, text: &[u8]) {
    assert!(std::fs::write(path, text).is_ok());
}

fn load(path: &Path) -> Config {
    Config::load_file(path, None).unwrap_or_else(|err| panic!("{err}"))
}

#[test]
fn a_line_not_in_utf8_is_listed_and_the_rest_reads() {
    let dir = folder("latin");
    let main = dir.join("config");
    // Latin-1, as an older editor saves it: a comment and a line.
    write(
        &main,
        b"# caf\xe9 au lait\nhints on\nworkspace 2 caf\xe9\nnumbers on\n",
    );
    let config = load(&main);
    assert!(config.hints && config.numbers);
    let lines: Vec<usize> = config.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [3], "{:?}", config.skipped);
    assert!(
        config.skipped[0].1.contains("UTF-8"),
        "{:?}",
        config.skipped
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_line_not_used_is_named_by_its_own_file_and_line() {
    let dir = folder("places");
    let main = dir.join("config");
    write(&main, b"include keys.conf\nnope\nexec nm-applet\n");
    write(&dir.join("keys.conf"), b"hints on\nnumbers on\nalso nope\n");
    let config = load(&main);
    assert!(config.hints);
    let issues = config.issues();
    assert_eq!(issues.len(), 3, "{issues:?}");
    assert_eq!(issues[0].0, 2, "{issues:?}");
    assert!(issues[0].1.contains("nope"), "{issues:?}");
    let at = |start: &str| {
        issues
            .iter()
            .find(|(_, why)| why.starts_with(start))
            .map(|(line, _)| *line)
    };
    assert_eq!(at("exec"), Some(3), "{issues:?}");
    assert_eq!(at("keys.conf: "), Some(3), "{issues:?}");
    // Read over another config, they are named the same.
    let read = i3tui_core::include::expand(&main, None).unwrap_or_default();
    let mut over = Config::default();
    assert_eq!(over.extend_file(&main, &read, true), Ok(()));
    assert_eq!(over.issues(), issues);
    assert!(over.extend_file(&main, &read, false).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_key_bound_twice_across_files_names_both_places() {
    let dir = folder("doubled");
    let main = dir.join("config");
    write(&main, b"include keys.conf\nbindsym $mod+t open\n");
    write(&dir.join("keys.conf"), b"hints on\nbindsym $mod+t kill\n");
    let config = load(&main);
    assert_eq!(config.doubled.len(), 1, "{:?}", config.doubled);
    let said = &config.doubled[0];
    assert!(said.starts_with("line 2: "), "{said}");
    assert!(said.contains("keys.conf line 2"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_include_that_finds_nothing_is_listed() {
    let dir = folder("nothing");
    let main = dir.join("config");
    write(&main, b"hints on\ninclude nowhere/*.conf\n");
    let config = load(&main);
    let issues = config.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].0, 2, "{issues:?}");
    assert!(issues[0].1.contains("nothing there"), "{issues:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_or_a_missing_file_is_an_error_naming_it() {
    let dir = folder("errors");
    for path in [dir.clone(), dir.join("missing")] {
        let Err(err) = Config::load_file(&path, None) else {
            panic!("{} does not load", path.display());
        };
        assert!(err.contains(&path.display().to_string()), "{err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `bin` lines: a relative folder is the config file's folder's, `~` the
/// home folder, and an absolute one as written; in the order written, a
/// folder marked `sudo` run as root. `sudo NAME` marks one program.
#[test]
fn bin_folders_are_the_files_own_and_the_homes() {
    let dir = folder("bin");
    let main = dir.join("config");
    write(
        &main,
        b"bin tools\nbin ~/progs\nbin /opt/desk/sbin sudo\nsudo orders-ui\n",
    );
    let home = dir.join("home");
    let Ok(config) = Config::load_file(&main, Some(&home)) else {
        panic!("it reads")
    };
    let bin = |folder: PathBuf, sudo: bool| Bin { folder, sudo };
    assert_eq!(
        config.bin,
        [
            bin(dir.join("tools"), false),
            bin(home.join("progs"), false),
            bin(PathBuf::from("/opt/desk/sbin"), true),
        ]
    );
    assert_eq!(config.sudo, ["orders-ui"]);
    assert!(config.issues().is_empty(), "{:?}", config.issues());
    // So for a file read over another config, and after a change to it.
    let mut over = Config::default();
    let Ok(read) = i3tui_core::include::expand(&main, Some(&home)) else {
        panic!("it reads")
    };
    assert!(over.extend_file(&main, &read, false).is_ok());
    assert_eq!(over.bin, config.bin);
    assert!(over.extend("default_pane table").is_ok());
    assert_eq!(over.bin, config.bin);
}
