//! The one way i3tui reads a file a person or a program put somewhere:
//! a config, a state file, a theme, a directory, a file previewed.
//!
//! - What's at the path is looked at before it's opened, so a device
//!   found there is never opened (opening a tape or a terminal does
//!   something).
//! - It's opened without waiting and looked at again through the handle,
//!   so a pipe or a device swapped in between is refused, not waited on.
//! - At most what the caller allows is read, whatever the file says its
//!   size is, so one that grows while it's read is no bigger.
//!
//! ```
//! let dir = std::env::temp_dir().join(format!("i3tui-file-doc-{}", std::process::id()));
//! std::fs::create_dir_all(&dir).unwrap();
//! let path = dir.join("conf");
//! std::fs::write(&path, "gaps 4\n").unwrap();
//! assert_eq!(i3tui_text::file::read(&path, 1024).unwrap(), b"gaps 4\n");
//! assert!(i3tui_text::file::read(&path, 3).is_err());
//! assert!(i3tui_text::file::read(&dir, 1024).is_err());
//! std::fs::remove_dir_all(&dir).unwrap();
//! ```

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::Path;

/// `path` opened to read, and its length then. Only a file opens: a
/// folder, a pipe, a socket or a device is an error, and so is a link to
/// one.
///
/// # Errors
///
/// It isn't there, it isn't a file, or it can't be opened.
pub fn open(path: &Path) -> io::Result<(File, u64)> {
    let meta = fs::metadata(path)?;
    if meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::IsADirectory,
            "a folder, not a file",
        ));
    }
    if !meta.is_file() {
        return Err(not_a_file());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // A pipe opens at once with no writer, and a terminal never
        // becomes this process's.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(not_a_file());
    }
    Ok((file, meta.len()))
}

/// The first `most` bytes of the file at `path`, and its length in all.
///
/// # Errors
///
/// As [`open`], or reading failed.
pub fn head(path: &Path, most: u64) -> io::Result<(Vec<u8>, u64)> {
    let (file, len) = open(path)?;
    let mut bytes = Vec::with_capacity(usize::try_from(most.min(len).min(64 * 1024)).unwrap_or(0));
    file.take(most).read_to_end(&mut bytes)?;
    Ok((bytes, len))
}

/// The whole file at `path`, an error when it holds more than `most`
/// bytes.
///
/// # Errors
///
/// As [`open`], reading failed, or it's over `most` bytes
/// ([`io::ErrorKind::FileTooLarge`]).
pub fn read(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let (file, len) = open(path)?;
    let too_big = || {
        io::Error::new(
            io::ErrorKind::FileTooLarge,
            format!("over {most} bytes, the most read of it"),
        )
    };
    if len > most {
        return Err(too_big());
    }
    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(too_big());
    }
    Ok(bytes)
}

/// [`read`] as text.
///
/// # Errors
///
/// As [`read`], or it isn't UTF-8 ([`io::ErrorKind::InvalidData`]).
pub fn read_text(path: &Path, most: u64) -> io::Result<String> {
    String::from_utf8(read(path, most)?)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.utf8_error()))
}

fn not_a_file() -> io::Error {
    io::Error::other("not a file: a pipe, a socket or a device")
}

#[cfg(test)]
mod tests {
    use super::{head, open, read, read_text};
    use std::io::ErrorKind;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("i3tui-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("{err}"));
        dir
    }

    #[test]
    fn a_file_reads_whole_and_one_too_big_is_refused() {
        let dir = folder("big");
        let path = dir.join("f");
        std::fs::write(&path, b"12345").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(read(&path, 5).ok().as_deref(), Some(&b"12345"[..]));
        assert_eq!(
            read(&path, 4).map_err(|err| err.kind()).err(),
            Some(ErrorKind::FileTooLarge)
        );
        assert_eq!(head(&path, 2).ok(), Some((b"12".to_vec(), 5)));
        assert_eq!(read_text(&path, 9).ok().as_deref(), Some("12345"));
        std::fs::write(&path, b"\xff").unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            read_text(&path, 9).map_err(|err| err.kind()).err(),
            Some(ErrorKind::InvalidData)
        );
        assert_eq!(
            open(&dir).map(|_| ()).map_err(|err| err.kind()).err(),
            Some(ErrorKind::IsADirectory)
        );
        assert_eq!(
            open(&dir.join("none"))
                .map(|_| ())
                .map_err(|err| err.kind())
                .err(),
            Some(ErrorKind::NotFound)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_and_a_device_are_refused_not_waited_on() {
        let dir = folder("pipe");
        let pipe = dir.join("p");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        if made.is_ok_and(|done| done.success()) {
            let (tx, rx) = std::sync::mpsc::channel();
            let at = pipe.clone();
            std::thread::spawn(move || {
                let _ = tx.send(read(&at, 1024).is_err());
            });
            let refused = rx.recv_timeout(std::time::Duration::from_secs(5));
            if refused.is_err() {
                // Let the reader go before failing.
                let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
            }
            assert_eq!(refused, Ok(true), "it waited on the pipe");
        }
        assert!(read(std::path::Path::new("/dev/zero"), 1024).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
