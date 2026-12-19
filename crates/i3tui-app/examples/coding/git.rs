//! What the app asks git: a file's diff, a search across files, and what
//! changed. Git runs as a program with its arguments, never through a
//! shell, always in the root folder, and only on paths inside it. Its
//! output is read up to a cap, as a huge repo can print a lot.

use std::collections::HashMap;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use super::files::Changes;

/// The most bytes of a diff read.
const MOST_DIFF: u64 = 4 << 20;

/// The most search hits kept.
pub(crate) const MOST_HITS: usize = 500;

/// A file's changes since the last commit.
pub(crate) struct Diff {
    pub(crate) path: PathBuf,
    /// The unified diff, empty when nothing changed.
    pub(crate) text: String,
    /// Whether git knows the file at all.
    pub(crate) tracked: bool,
}

/// One line a search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) path: PathBuf,
    /// Its path from the root, as shown.
    pub(crate) shown: String,
    pub(crate) line: u64,
    pub(crate) text: String,
}

/// What a search found.
pub(crate) struct Found {
    pub(crate) query: String,
    pub(crate) hits: Vec<Hit>,
    /// Whether it stopped at [`MOST_HITS`].
    pub(crate) cut: bool,
}

/// The branch and what changed.
pub(crate) struct Status {
    pub(crate) branch: Option<String>,
    pub(crate) changes: Changes,
}

/// `git` in `root`. A repo's own config can name programs for git to
/// run, so the ones a read could start are turned off.
fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(["--no-pager", "-c", "core.fsmonitor=false"])
        .args(["-c", "core.quotepath=false"])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

/// `path` from `root`, when it's inside it. Links are followed first, so
/// one pointing out of the folder is refused.
pub(crate) fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let real = path.canonicalize().ok()?;
    real.strip_prefix(root).ok().map(Path::to_path_buf)
}

/// The first `most` bytes `command` prints, and whether it ended well.
fn run(mut command: Command, most: u64) -> Option<(String, bool)> {
    let mut child = command.spawn().ok()?;
    let mut out = Vec::new();
    child.stdout.take()?.take(most).read_to_end(&mut out).ok()?;
    let ok = finish(child);
    Some((String::from_utf8_lossy(&out).into_owned(), ok))
}

/// Waits for `child`, ending it first if it's still printing past the
/// cap. True when it ended well.
fn finish(mut child: Child) -> bool {
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
    }
    child.wait().is_ok_and(|status| status.success())
}

/// One line git prints, trimmed.
fn line(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = git(root);
    command.args(args);
    let (out, ok) = run(command, 4096)?;
    let out = out.trim();
    (ok && !out.is_empty()).then(|| out.to_owned())
}

/// Whether `root` is in a git work tree.
pub(crate) fn is_repo(root: &Path) -> bool {
    line(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() == Some("true")
}

/// The diff of `path` against the last commit, staged changes too.
pub(crate) fn diff(root: &Path, path: &Path) -> Diff {
    let mut found = Diff {
        path: path.to_path_buf(),
        text: String::new(),
        tracked: false,
    };
    let Some(rel) = inside(root, path) else {
        return found;
    };
    let rel = rel.to_string_lossy().into_owned();
    found.tracked = line(root, &["ls-files", "--full-name", "--", &rel]).is_some();
    if !found.tracked {
        return found;
    }
    let mut command = git(root);
    command
        .args([
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "HEAD",
        ])
        .args(["--", &rel]);
    found.text = if let Some((text, true)) = run(command, MOST_DIFF) {
        text
    } else {
        // No commit yet: what's changed since it was added.
        let mut command = git(root);
        command
            .args(["diff", "--no-ext-diff", "--no-textconv", "--no-color"])
            .args(["--", &rel]);
        run(command, MOST_DIFF)
            .map(|(text, _)| text)
            .unwrap_or_default()
    };
    found
}

/// Lines holding `query` in the files under `root`, untracked ones too.
/// Outside a repo it searches the folder as it is.
pub(crate) fn grep(root: &Path, query: &str, repo: bool) -> Found {
    let mut found = Found {
        query: query.to_owned(),
        hits: Vec::new(),
        cut: false,
    };
    let mut command = git(root);
    command.args(["grep", "-n", "-I", "-z", "--no-color", "-F", "-i"]);
    command.arg(if repo { "--untracked" } else { "--no-index" });
    // -e, so a query starting with a dash is still a query.
    command.args(["-e", query]);
    let Ok(mut child) = command.spawn() else {
        return found;
    };
    if let Some(out) = child.stdout.take() {
        // Each hit is `path NUL line NUL text`.
        for row in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let row = String::from_utf8_lossy(&row);
            let mut parts = row.splitn(3, '\0');
            let (Some(shown), Some(n), Some(text)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            found.hits.push(Hit {
                path: root.join(shown),
                shown: shown.to_owned(),
                line: n.parse().unwrap_or(0),
                text: text.trim().to_owned(),
            });
            if found.hits.len() >= MOST_HITS {
                found.cut = true;
                break;
            }
        }
    }
    finish(child);
    found
}

/// The branch, and every changed or new file under `root`.
pub(crate) fn status(root: &Path) -> Status {
    let branch = line(root, &["rev-parse", "--abbrev-ref", "HEAD"]);
    let top = line(root, &["rev-parse", "--show-toplevel"])
        .and_then(|top| PathBuf::from(top).canonicalize().ok());
    let mut files = HashMap::new();
    if let Some(top) = top {
        let mut command = git(root);
        command.args(["status", "--porcelain=v1", "-z", "--untracked-files=all"]);
        if let Some((out, true)) = run(command, MOST_DIFF) {
            let mut entries = out.split('\0');
            while let Some(entry) = entries.next() {
                let (Some(code), Some(path)) = (entry.get(..2), entry.get(3..)) else {
                    continue;
                };
                // A rename is followed by the name it had.
                if code.contains('R') || code.contains('C') {
                    entries.next();
                }
                let letter = match code {
                    "??" => '?',
                    _ => code.trim().chars().next().unwrap_or('M'),
                };
                files.insert(top.join(path), letter);
            }
        }
    }
    Status {
        branch,
        changes: Changes::new(files),
    }
}
