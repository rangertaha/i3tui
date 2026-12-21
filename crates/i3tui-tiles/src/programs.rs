//! The programs an app runs in a pane: every executable file in its
//! program folders, the `bin/` beside the app first, then each config
//! `bin` line's. The picker lists them in its Programs tab, and
//! `program NAME` opens one in a new pane, in a terminal.
//!
//! A name in two folders is the first folder's. Files starting with `.`
//! are left out, and so is anything that isn't a file you may run (a
//! folder, a file without an execute bit, a link to nothing).

use std::path::{Path, PathBuf};

/// The kind of pane a program runs in: what a session saves it as.
pub const PROGRAM: &str = "program";

/// A program found in a program folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Its file name: what the picker and `program NAME` call it.
    pub name: String,
    /// The file.
    pub path: PathBuf,
}

/// The `bin/` folder beside the running app, if it can be told.
#[must_use]
pub fn beside_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("bin"))
}

/// The program folders: `beside` first (the `bin/` beside the app), then
/// `more` (the config's `bin` lines), each once.
#[must_use]
pub fn folders(beside: Option<PathBuf>, more: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for folder in beside.into_iter().chain(more.iter().cloned()) {
        if !out.contains(&folder) {
            out.push(folder);
        }
    }
    out
}

/// Every program in `folders`, by name; a folder that isn't there or
/// can't be read gives none.
#[must_use]
pub fn find(folders: &[PathBuf]) -> Vec<Program> {
    let mut out: Vec<Program> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut here: Vec<Program> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let path = entry.path();
                (!name.starts_with('.') && runnable(&path)).then_some(Program { name, path })
            })
            .collect();
        here.sort_by(|a, b| a.name.cmp(&b.name));
        for program in here {
            if !out.iter().any(|p| p.name == program.name) {
                out.push(program);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// A file, or a link to one, that may be run.
fn runnable(path: &Path) -> bool {
    // Follows a link, so a link to nothing isn't one.
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &Path, mode: u32) {
        std::fs::write(path, "#!/bin/sh\n").unwrap_or_default();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
        }
        #[cfg(not(unix))]
        let _ = mode;
    }

    #[test]
    fn only_files_you_may_run_are_listed_by_name_the_first_folder_winning() {
        let root = std::env::temp_dir().join(format!("i3tui-programs-{}", std::process::id()));
        let (first, second) = (root.join("a"), root.join("b"));
        let _ = std::fs::create_dir_all(&first);
        let _ = std::fs::create_dir_all(second.join("folder"));
        file(&first.join("orders"), 0o755);
        file(&first.join("notes.txt"), 0o644);
        file(&first.join(".hidden"), 0o755);
        file(&second.join("orders"), 0o755);
        file(&second.join("blotter"), 0o700);
        let found = find(&folders(Some(first.clone()), &[second, root.join("none")]));
        let _ = std::fs::remove_dir_all(&root);
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        #[cfg(unix)]
        assert_eq!(names, ["blotter", "orders"]);
        let orders = found.iter().find(|p| p.name == "orders");
        assert_eq!(orders.map(|p| p.path.clone()), Some(first.join("orders")));
    }

    #[test]
    fn a_folder_named_twice_is_looked_in_once() {
        let a = PathBuf::from("/x/bin");
        assert_eq!(
            folders(Some(a.clone()), &[a.clone(), "/y".into()]),
            [a, "/y".into()]
        );
    }
}
