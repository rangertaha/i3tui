//! The socket: its modes, and a socket already there taken away only
//! when nothing answers on it.

use std::io::ErrorKind;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixListener;

use i3tui_fdc3_agent::socket;

fn mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).map_or(0, |m| m.permissions().mode() & 0o777)
}

#[test]
fn the_folder_and_socket_are_the_users_alone() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("made").join("fdc3.sock");
    let listener = socket::listen(&path, false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mode(&dir.path().join("made")), 0o700, "a folder made here");
    assert_eq!(mode(&path), 0o600);
    drop(listener);
    // The default folder is kept 0700 whatever it was.
    let own = dir.path().join("own");
    std::fs::create_dir(&own).unwrap_or_else(|e| panic!("{e}"));
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|e| panic!("{e}"));
    let listener = socket::listen(&own.join("fdc3.sock"), true).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mode(&own), 0o700);
    drop(listener);
    // A folder given is left as it was.
    let given = dir.path().join("given");
    std::fs::create_dir(&given).unwrap_or_else(|e| panic!("{e}"));
    std::fs::set_permissions(&given, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|e| panic!("{e}"));
    let listener =
        socket::listen(&given.join("fdc3.sock"), false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mode(&given), 0o755);
    drop(listener);
}

#[test]
fn a_stale_socket_is_taken_away_and_a_live_one_left() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("fdc3.sock");
    // An agent that died: its socket is there, nothing answers.
    drop(UnixListener::bind(&path).unwrap_or_else(|e| panic!("{e}")));
    assert!(path.exists());
    let listener = socket::listen(&path, false).unwrap_or_else(|e| panic!("stale: {e}"));
    // One running: refused, and its socket left.
    let again = socket::listen(&path, false);
    assert!(again.is_err_and(|e| e.kind() == ErrorKind::AddrInUse));
    assert!(std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_socket()));
    drop(listener);
    // Not a socket: left alone.
    let file = dir.path().join("file.sock");
    std::fs::write(&file, "mine").unwrap_or_else(|e| panic!("{e}"));
    assert!(socket::listen(&file, false).is_err());
    assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some("mine"));
}
