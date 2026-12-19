//! A theme file is read bounded, and a pipe in its place is refused, not
//! waited on.

use i3tui_theme::{LARGEST, Theme};

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("i3tui-theme-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    dir
}

#[test]
fn a_theme_file_too_big_is_refused_not_read() {
    let dir = folder("big");
    let path = dir.join("huge.toml");
    let made = std::fs::File::create(&path).and_then(|file| file.set_len(LARGEST + 1));
    assert!(made.is_ok(), "{made:?}");
    assert!(Theme::from_file(&path).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
fn a_pipe_where_a_theme_file_was_is_refused_not_waited_on() {
    let dir = folder("pipe");
    let pipe = dir.join("night.toml");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    if !made.is_ok_and(|done| done.success()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let at = pipe.clone();
    std::thread::spawn(move || {
        let _ = tx.send(Theme::from_file(&at).is_err());
    });
    let refused = rx.recv_timeout(std::time::Duration::from_secs(5));
    if refused.is_err() {
        // Let the reader go before failing.
        let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(refused, Ok(true), "it waited on the pipe");
}
