//! The one way i3tui writes a file it keeps for you: a session, a state
//! file, saved settings. Read them back with [`crate::file`].
//!
//! - It's written to a file beside it first, then renamed over it, so a
//!   reader finds the old file or the new one, never part of one.
//! - The file is private to you (`0600`), as what's kept can hold folders,
//!   command lines and environments.
//! - Its folder is made when it isn't there.
//!
//! ```
//! let dir = std::env::temp_dir().join(format!("i3tui-save-doc-{}", std::process::id()));
//! let path = dir.join("kept").join("state.toml");
//! i3tui_text::save::write(&path, b"width = 30\n").unwrap();
//! assert_eq!(i3tui_text::file::read(&path, 1024).unwrap(), b"width = 30\n");
//! std::fs::remove_dir_all(&dir).unwrap();
//! ```

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// How many writes this process has started, to name each one's part file.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to `path`, whole or not at all, making its folder.
///
/// # Errors
///
/// The folder or the file can't be written. Nothing half-written is left
/// beside it.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        // Only fills in what's missing: a folder you made private stays so.
        fs::create_dir_all(folder)?;
    }
    // Each write has a part file of its own. With one name for all, two
    // writes at once, from two threads or two copies of the app, write
    // into the same file and one rename finds it gone.
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}-{n}.part", std::process::id()));
    let part = path.with_file_name(name);
    let written = write_part(&part, bytes).and_then(|()| fs::rename(&part, path));
    if written.is_err() {
        // A disk that filled, or a rename refused.
        let _ = fs::remove_file(&part);
    }
    written
}

/// `bytes` written to `part`, private and on the disk before it takes
/// the name.
fn write_part(part: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(part)?;
    // A part file left from before keeps its old mode through `open`.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    io::Write::write_all(&mut file, bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::write;

    #[test]
    fn a_file_is_replaced_whole_and_no_part_file_is_left() {
        let dir = std::env::temp_dir().join(format!("i3tui-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("a").join("f");
        write(&path, b"one").unwrap_or_else(|err| panic!("{err}"));
        write(&path, b"two").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(std::fs::read(&path).ok().as_deref(), Some(&b"two"[..]));
        let left: Vec<_> = std::fs::read_dir(dir.join("a"))
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        assert_eq!(left, ["f"], "no part file is left");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&path).map(|meta| meta.permissions().mode() & 0o777);
            assert_eq!(mode.ok(), Some(0o600));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_writes_at_once_both_land_whole() {
        let dir = std::env::temp_dir().join(format!("i3tui-save-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("state.toml");
        let (a, b) = (vec![b'a'; 64 * 1024], vec![b'b'; 64 * 1024]);
        std::thread::scope(|scope| {
            for bytes in [&a, &b] {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..40 {
                        write(path, bytes).unwrap_or_else(|err| panic!("{err}"));
                    }
                });
            }
        });
        let now = std::fs::read(&path).unwrap_or_default();
        assert!(now == a || now == b, "a mix of both, {} bytes", now.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
