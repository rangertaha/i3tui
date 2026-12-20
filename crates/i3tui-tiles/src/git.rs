//! What git says of a pane's directory, for its status line: the branch,
//! read from the repository's `HEAD` as it is asked, and the changes,
//! counted by `git status` on a thread of their own every few seconds
//! (a frame never waits on git).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// A repository's branch and the files changed in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Git {
    /// The branch, or the commit's first seven characters when none is
    /// checked out.
    pub(crate) branch: String,
    /// New files, untracked ones too.
    pub(crate) added: usize,
    /// Files changed.
    pub(crate) changed: usize,
    /// Files deleted.
    pub(crate) deleted: usize,
}

/// How long changes counted are taken as they are.
const FRESH: Duration = Duration::from_secs(3);

/// A repository's changes as last counted, and when.
#[derive(Default)]
struct Counted {
    at: Option<Instant>,
    counts: (usize, usize, usize),
    counting: bool,
    /// The branch as git names it, for a repository whose `HEAD` file
    /// names none ([`STUB`]).
    branch: Option<String>,
}

/// What a reftable repository's `HEAD` file says, whatever is checked
/// out (its refs are in its tables): asked of git instead.
const STUB: &str = ".invalid";

fn counted() -> &'static Mutex<HashMap<PathBuf, Counted>> {
    static COUNTED: OnceLock<Mutex<HashMap<PathBuf, Counted>>> = OnceLock::new();
    COUNTED.get_or_init(Mutex::default)
}

/// The most of a `.git` file or a `HEAD` read: both are a line.
const MOST_READ: usize = 4096;

/// The small file at `path` as text, none unless it's a file. Read as
/// each frame draws, so through the bounded reader: a pipe there is
/// never waited on, and a huge file is never read whole.
fn small_file(path: &Path) -> Option<String> {
    let (bytes, _) = i3tui_content::preview::head(path, MOST_READ).ok()?;
    String::from_utf8(bytes).ok()
}

/// The repository `dir` is in: its top directory and its git directory.
fn repository(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    for top in dir.ancestors() {
        let dot = top.join(".git");
        if dot.is_dir() {
            return Some((top.to_owned(), dot));
        }
        // A worktree's or a submodule's: `gitdir: <path>`.
        if let Some(text) = small_file(&dot)
            && let Some(path) = text.trim().strip_prefix("gitdir: ")
        {
            return Some((top.to_owned(), top.join(path)));
        }
    }
    None
}

/// The branch `HEAD` names, else its commit, short.
fn branch(git_dir: &Path) -> Option<String> {
    let head = small_file(&git_dir.join("HEAD"))?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: ") {
        Some(name) => name.strip_prefix("refs/heads/").unwrap_or(name).to_owned(),
        None => head.chars().take(7).collect(), // ascii: a hex hash
    })
}

/// What `git` says in `top`, run with `args`: none when it fails. Never
/// with the optional locks: a look from outside never refreshes the
/// index (`index.lock` taken every few seconds would fail the person's
/// own `git add` or `git commit` at random).
fn git(top: &Path, args: &[&str]) -> Option<String> {
    let mut program = i3tui_runtime::Program::new("git")
        .args(["--no-optional-locks"])
        .args(args.iter().copied());
    program.cwd = Some(top.to_owned());
    let (out, exit) = i3tui_runtime::output(&program, MOST_STATUS, WITHIN).ok()?;
    exit.ok()
        .then(|| String::from_utf8_lossy(&out).into_owned())
}

/// The most of what git says that's read: a status of more files than
/// this holds is counted short.
const MOST_STATUS: usize = 4 << 20;

/// How long git may take before it's stopped, with what it started.
const WITHIN: Duration = Duration::from_secs(10);

/// Added, changed and deleted, as `git status --porcelain` lists them.
fn count(top: &Path) -> Option<(usize, usize, usize)> {
    git(top, &["status", "--porcelain=v1", "--no-renames"]).map(|listed| tally(&listed))
}

/// The branch checked out in `top`, as git names it, else its commit,
/// short.
fn asked_branch(top: &Path) -> Option<String> {
    git(top, &["symbolic-ref", "--short", "-q", "HEAD"])
        .or_else(|| git(top, &["rev-parse", "--short=7", "HEAD"]))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// Counts `git status --porcelain` lines: untracked or added, deleted,
/// the rest changed.
fn tally(listed: &str) -> (usize, usize, usize) {
    listed
        .lines()
        .fold((0, 0, 0), |(added, changed, deleted), line| {
            let status = line.get(..2).unwrap_or("");
            if status == "??" || status.starts_with('A') {
                (added + 1, changed, deleted)
            } else if status.contains('D') {
                (added, changed, deleted + 1)
            } else if status.trim().is_empty() {
                (added, changed, deleted)
            } else {
                (added, changed + 1, deleted)
            }
        })
}

/// What git says of `dir`: none when it is in no repository. The changes
/// are as last counted, a count started when they are stale.
pub(crate) fn of(dir: &Path) -> Option<Git> {
    let (top, git_dir) = repository(dir)?;
    let branch = branch(&git_dir)?;
    let stub = branch == STUB;
    let mut all = counted().lock().unwrap_or_else(PoisonError::into_inner);
    let entry = all.entry(top.clone()).or_default();
    let stale = entry.at.is_none_or(|at| at.elapsed() > FRESH);
    if stale && !entry.counting {
        entry.counting = true;
        let spawned = std::thread::Builder::new()
            .name("i3tui-git".to_owned())
            .spawn(move || {
                let counts = count(&top);
                let asked = stub.then(|| asked_branch(&top)).flatten();
                let mut all = counted().lock().unwrap_or_else(PoisonError::into_inner);
                let entry = all.entry(top).or_default();
                entry.counting = false;
                entry.at = Some(Instant::now());
                entry.counts = counts.unwrap_or_default();
                entry.branch = asked;
            });
        if spawned.is_err() {
            entry.counting = false;
        }
    }
    let (added, changed, deleted) = entry.counts;
    // A reftable repository's: as git last named it (none yet: none).
    let branch = if stub {
        entry.branch.clone().unwrap_or_default()
    } else {
        branch
    };
    Some(Git {
        branch,
        added,
        changed,
        deleted,
    })
}

/// The branch of the repository `dir` is in (its commit, short, when
/// none is checked out), as a pane's status line shows it: read from its
/// `HEAD`, nothing run; a reftable repository's as git last named it.
#[must_use]
pub fn branch_of(dir: &Path) -> Option<String> {
    let (_, git_dir) = repository(dir)?;
    let branch = branch(&git_dir)?;
    if branch == STUB {
        return of(dir).map(|git| git.branch);
    }
    Some(branch)
}

/// `path`, home as `~`.
pub(crate) fn short_path(path: &Path) -> String {
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) if !home.as_os_str().is_empty() => match path.strip_prefix(&home) {
            Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        },
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_pipe_for_a_git_file_or_head_is_never_waited_on() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let pipe = |path: &Path| {
            std::process::Command::new("mkfifo")
                .arg(path)
                .status()
                .is_ok_and(|made| made.success())
        };
        let worktree = dir.path().join("worktree");
        let repo = dir.path().join("repo");
        let _ = std::fs::create_dir_all(&worktree);
        let _ = std::fs::create_dir_all(repo.join(".git"));
        if !pipe(&worktree.join(".git")) || !pipe(&repo.join(".git/HEAD")) {
            return;
        }
        // On a thread, so a wait fails the test rather than hanging it.
        let (send, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send((branch_of(&worktree), branch_of(&repo)));
        });
        let found = heard.recv_timeout(Duration::from_secs(5));
        assert_eq!(found, Ok((None, None)));
    }

    #[test]
    fn porcelain_lines_are_counted_by_their_status() {
        let listed = " M a.rs\nM  b.rs\n?? new.rs\nA  added.rs\n D gone.rs\nMM both.rs\n";
        assert_eq!(tally(listed), (2, 3, 1));
    }

    #[test]
    fn a_reftable_repository_s_branch_is_asked_of_git() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        // What git says goes nowhere: an older git refuses the option.
        let made = std::process::Command::new("git")
            .args(["init", "-q", "-b", "work", "--ref-format=reftable"])
            .arg(dir.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if !made.is_ok_and(|made| made.success()) {
            return; // A git without reftable.
        }
        assert_eq!(branch(&dir.path().join(".git")).as_deref(), Some(STUB));
        assert_eq!(asked_branch(dir.path()).as_deref(), Some("work"));
        // As the status line has it, once counted.
        let until = Instant::now() + Duration::from_secs(10);
        let mut said = of(dir.path()).map(|git| git.branch);
        while said.as_deref() != Some("work") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            said = of(dir.path()).map(|git| git.branch);
        }
        assert_eq!(said.as_deref(), Some("work"));
    }

    #[test]
    fn a_head_naming_no_branch_is_never_shown_as_one() {
        // A reftable repository's `HEAD` file, made by hand: no git asked
        // for the option, so it runs whatever git there is.
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let git_dir = dir.path().join(".git");
        if std::fs::create_dir_all(&git_dir).is_err()
            || std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/.invalid\n").is_err()
        {
            return;
        }
        assert_eq!(branch(&git_dir).as_deref(), Some(STUB));
        let shown = of(dir.path()).map(|git| git.branch);
        assert_ne!(shown.as_deref(), Some(STUB));
        assert_ne!(branch_of(dir.path()).as_deref(), Some(STUB));
    }

    #[test]
    fn counting_never_writes_the_repository_s_index() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let top = dir.path();
        let run = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(top)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .output()
                .is_ok_and(|out| out.status.success())
        };
        let file = top.join("a.txt");
        if !run(&["init", "-q"]) || std::fs::write(&file, "a\n").is_err() {
            return;
        }
        if !run(&["add", "a.txt"]) || !run(&["commit", "-q", "-m", "a"]) {
            return;
        }
        // The file touched, its text the same: its stat in the index stale,
        // what a status with optional locks writes the index again for.
        std::thread::sleep(Duration::from_millis(1100));
        if std::fs::write(&file, "a\n").is_err() {
            return;
        }
        let index = top.join(".git/index");
        let before = std::fs::metadata(&index)
            .and_then(|meta| meta.modified())
            .ok();
        assert_eq!(count(top), Some((0, 0, 0)));
        let after = std::fs::metadata(&index)
            .and_then(|meta| meta.modified())
            .ok();
        assert_eq!(before, after, "the index left as it was");
    }

    #[test]
    fn head_names_its_branch_or_its_commit() {
        let dir = std::env::temp_dir().join(format!("i3tui-git-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(dir.join("HEAD"), "ref: refs/heads/main\n").ok();
        assert_eq!(branch(&dir).as_deref(), Some("main"));
        std::fs::write(dir.join("HEAD"), "0123456789abcdef\n").ok();
        assert_eq!(branch(&dir).as_deref(), Some("0123456"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
