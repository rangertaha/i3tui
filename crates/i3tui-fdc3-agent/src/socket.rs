//! The agent's socket: its folder kept to the user, a socket left by an
//! agent that died taken away, one an agent still answers on left alone.

use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

/// The socket's mode: the user's alone.
const SOCKET_MODE: u32 = 0o600;

/// Its folder's mode, for one made here: the user's alone.
const DIR_MODE: u32 = 0o700;

/// Listens on `path`. A folder missing on the way is made, mode 0700,
/// and with `own_dir` (the default `$XDG_RUNTIME_DIR/i3tui`) the folder
/// is set to 0700 whatever it was. A socket already there is taken away
/// only when nothing answers on it; anything else there is left, and
/// refused.
pub fn listen(path: &Path, own_dir: bool) -> io::Result<UnixListener> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        DirBuilder::new()
            .recursive(true)
            .mode(DIR_MODE)
            .create(dir)?;
        if own_dir {
            fs::set_permissions(dir, Permissions::from_mode(DIR_MODE))?;
        }
    }
    clear_stale(path)?;
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

/// Takes away a socket at `path` that nothing answers on. One that an
/// agent answers on is `AddrInUse`, and a file that isn't a socket is
/// left alone and refused.
pub fn clear_stale(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if !meta.file_type().is_socket() {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "something that isn't a socket is there: left alone",
        ));
    }
    if UnixStream::connect(path).is_ok() {
        return Err(io::Error::new(
            ErrorKind::AddrInUse,
            "an agent already answers on it",
        ));
    }
    fs::remove_file(path)
}
