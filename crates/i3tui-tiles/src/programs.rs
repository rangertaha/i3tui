//! The programs an app runs in a pane: every executable file in its
//! program folders, the `bin/` beside the app first, then each config
//! `bin` line's. The picker lists them in its Programs tab, and
//! `program NAME` opens one in a new pane, in a terminal.
//!
//! A name in two folders is the first folder's. Files starting with `.`
//! are left out, and so is anything that isn't a file you may run (a
//! folder, a file without an execute bit, a link to nothing).
//!
//! A program runs as root, through sudo, when its folder's `bin` line
//! says `sudo`, a `sudo NAME` line names it, or its file is root's and
//! only root may run it (and the app isn't root already).

use std::path::{Path, PathBuf};

use i3tui_core::config::Bin;

/// The kind of pane a program runs in: what a session saves it as.
pub const PROGRAM: &str = "program";

/// A program found in a program folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Its file name: what the picker and `program NAME` call it.
    pub name: String,
    /// The file.
    pub path: PathBuf,
    /// Run as root, through sudo.
    pub root: bool,
}

/// The `bin/` folder beside the running app, if it can be told.
#[must_use]
pub fn beside_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("bin"))
}

/// The program folders: `beside` first (the `bin/` beside the app), then
/// `more` (the config's `bin` lines), each once, run as root when any
/// line naming it says so.
#[must_use]
pub fn folders(beside: Option<PathBuf>, more: &[Bin]) -> Vec<Bin> {
    let beside = beside.map(|folder| Bin {
        folder,
        sudo: false,
    });
    let mut out: Vec<Bin> = Vec::new();
    for bin in beside.into_iter().chain(more.iter().cloned()) {
        match out.iter_mut().find(|seen| seen.folder == bin.folder) {
            Some(seen) => seen.sudo |= bin.sudo,
            None => out.push(bin),
        }
    }
    out
}

/// Every program in `folders`, by name, those `sudo` names run as root;
/// a folder that isn't there or can't be read gives none.
#[must_use]
pub fn find(folders: &[Bin], sudo: &[String]) -> Vec<Program> {
    let mut out: Vec<Program> = Vec::new();
    for bin in folders {
        let Ok(entries) = std::fs::read_dir(&bin.folder) else {
            continue;
        };
        let mut here: Vec<Program> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let path = entry.path();
                if name.starts_with('.') || !runnable(&path) {
                    return None;
                }
                let root = bin.sudo || sudo.contains(&name) || roots_alone(&path);
                Some(Program { name, path, root })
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

/// Whether `path` is root's and only root may run it, the app not being
/// root: a program to run through sudo.
fn roots_alone(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        // Whose this process is: `/proc/self` is its own.
        let me = std::fs::metadata("/proc/self").map(|m| m.uid());
        let Ok(file) = std::fs::metadata(path) else {
            return false;
        };
        owner_alone_runs(file.uid(), file.mode(), me.ok())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        false
    }
}

/// A file of owner `uid` and `mode` that only root may run, for the user
/// `me`: root's, run by its owner alone, and `me` not root.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const fn owner_alone_runs(uid: u32, mode: u32, me: Option<u32>) -> bool {
    let Some(me) = me else {
        return false;
    };
    uid == 0 && mode & 0o100 != 0 && mode & 0o011 == 0 && me != 0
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

    fn bin(folder: PathBuf, sudo: bool) -> Bin {
        Bin { folder, sudo }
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
        let found = find(
            &folders(
                Some(first.clone()),
                &[bin(second, false), bin(root.join("none"), false)],
            ),
            &[],
        );
        let _ = std::fs::remove_dir_all(&root);
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        #[cfg(unix)]
        assert_eq!(names, ["blotter", "orders"]);
        let orders = found.iter().find(|p| p.name == "orders");
        assert_eq!(orders.map(|p| p.path.clone()), Some(first.join("orders")));
    }

    #[test]
    fn a_folder_marked_sudo_or_a_program_named_runs_as_root() {
        let root = std::env::temp_dir().join(format!("i3tui-programs-sudo-{}", std::process::id()));
        let (plain, sbin) = (root.join("bin"), root.join("sbin"));
        let _ = std::fs::create_dir_all(&plain);
        let _ = std::fs::create_dir_all(&sbin);
        file(&plain.join("orders"), 0o755);
        file(&plain.join("blotter"), 0o755);
        file(&sbin.join("netcfg"), 0o755);
        let found = find(
            &folders(None, &[bin(plain, false), bin(sbin, true)]),
            &["blotter".to_owned()],
        );
        let _ = std::fs::remove_dir_all(&root);
        let as_root: Vec<(&str, bool)> = found.iter().map(|p| (p.name.as_str(), p.root)).collect();
        assert_eq!(
            as_root,
            [("blotter", true), ("netcfg", true), ("orders", false)]
        );
    }

    #[test]
    fn a_file_only_root_may_run_is_taken_to_need_sudo_unless_you_are_root() {
        assert!(owner_alone_runs(0, 0o700, Some(1000)));
        assert!(
            owner_alone_runs(0, 0o744, Some(1000)),
            "readable, not runnable, by others"
        );
        assert!(!owner_alone_runs(0, 0o755, Some(1000)), "anyone may run it");
        assert!(
            !owner_alone_runs(0, 0o710, Some(1000)),
            "its group may run it"
        );
        assert!(!owner_alone_runs(1000, 0o700, Some(1000)), "yours");
        assert!(!owner_alone_runs(0, 0o700, Some(0)), "you are root");
        assert!(!owner_alone_runs(0, 0o700, None), "can't tell who you are");
    }

    #[test]
    fn a_folder_named_twice_is_looked_in_once_as_root_if_either_says() {
        let a = PathBuf::from("/x/bin");
        assert_eq!(
            folders(
                Some(a.clone()),
                &[bin(a.clone(), true), bin("/y".into(), false)]
            ),
            [bin(a, true), bin("/y".into(), false)]
        );
    }
}
