//! What a Terminal and an Editor's program share: a screen that reads
//! what a program writes as a VT100 would, the pseudo-terminal the
//! program runs in, and keys as the bytes a terminal sends. One of each,
//! so a fix lands once.
//!
//! A program is a path and its arguments, never a line for a shell to
//! read, so nothing typed or read is ever run as a command.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use i3tui_kernel::{KeyCode, KeyEvent, Mods, StreamSender};

/// What a program asked for as it wrote: a title, the bell.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    pub(crate) title: Option<String>,
    pub(crate) bell: bool,
}

impl vt100::Callbacks for Asked {
    fn audible_bell(&mut self, _: &mut vt100::Screen) {
        self.bell = true;
    }

    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.title = Some(String::from_utf8_lossy(title).into_owned());
    }
}

/// The screen, shared by the thread that reads the program and the
/// render that draws it.
pub(crate) type Screen = Arc<Mutex<vt100::Parser<Asked>>>;

/// A screen `rows` by `cols`, keeping `scrollback` lines above it.
pub(crate) fn screen(rows: u16, cols: u16, scrollback: usize) -> Screen {
    Arc::new(Mutex::new(vt100::Parser::new_with_callbacks(
        rows.max(1).try_into().unwrap_or(std::num::NonZeroU16::MIN),
        cols.max(1).try_into().unwrap_or(std::num::NonZeroU16::MIN),
        scrollback,
        Asked::default(),
    )))
}

/// The screen, locked. A thread that panicked holding it left it as
/// whole as a write leaves it.
pub(crate) fn lock(screen: &Screen) -> std::sync::MutexGuard<'_, vt100::Parser<Asked>> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A program to run: its path or name, its arguments, where and with
/// what added to its environment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Program {
    pub(crate) command: String,
    pub(crate) args: Vec<String>,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) env: Vec<(String, String)>,
}

impl Program {
    /// Your `$SHELL`, else `/bin/sh`.
    pub(crate) fn shell() -> Self {
        Self {
            command: std::env::var("SHELL")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "/bin/sh".to_owned()),
            ..Self::default()
        }
    }

    /// Its name, as a border says it: the last part of its path.
    pub(crate) fn name(&self) -> &str {
        self.command.rsplit('/').next().unwrap_or(&self.command)
    }
}

/// What the reading thread says.
#[cfg_attr(not(feature = "terminal"), allow(dead_code))]
pub(crate) enum Heard {
    /// The program wrote, and the screen has it.
    Wrote,
    /// The program ended, with its exit code.
    Ended(u32),
}

/// A program running in a pseudo-terminal: what resizes it, types into
/// it and stops it.
#[cfg_attr(not(feature = "terminal"), allow(dead_code))]
pub(crate) struct Running {
    #[cfg(feature = "terminal")]
    master: Box<dyn portable_pty::MasterPty + Send>,
    #[cfg(feature = "terminal")]
    killer: Box<dyn portable_pty::ChildKiller + Send + Sync>,
    writer: Box<dyn Write + Send>,
}

impl Running {
    /// Tells the program its new size.
    pub(crate) fn resize(&self, rows: u16, cols: u16) {
        #[cfg(feature = "terminal")]
        {
            let _ = self.master.resize(portable_pty::PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        #[cfg(not(feature = "terminal"))]
        let _ = (rows, cols);
    }

    /// Types `bytes` into the program.
    pub(crate) fn send(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Stops the program.
    pub(crate) fn stop(&mut self) {
        #[cfg(feature = "terminal")]
        {
            let _ = self.killer.kill();
        }
    }
}

/// Starts `program` in a pseudo-terminal the screen's size. What it
/// writes goes to `screen` on a thread of its own, and `heard` is told.
#[cfg(feature = "terminal")]
pub(crate) fn spawn(
    program: &Program,
    screen: &Screen,
    heard: StreamSender<Heard>,
) -> Result<Running, String> {
    use std::io::Read;

    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    let (rows, cols) = lock(screen).screen().size();
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: rows.get(),
            cols: cols.get(),
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("no pseudo-terminal: {e}"))?;
    let mut command = CommandBuilder::new(&program.command);
    command.args(&program.args);
    if let Some(cwd) = program.cwd.clone().or_else(|| std::env::current_dir().ok()) {
        command.cwd(cwd);
    }
    command.env("TERM", "xterm-256color");
    for (key, value) in &program.env {
        command.env(key, value);
    }
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("the program's output: {e}"))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("the program's input: {e}"))?;
    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| format!("{}: {e}", program.command))?;
    // The program holds the other end now, so its output ends with it.
    drop(pair.slave);
    let killer = child.clone_killer();
    let screen = Arc::clone(screen);
    std::thread::Builder::new()
        .name("i3tui-terminal".to_owned())
        .spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        lock(&screen).process(&buf[..n]);
                        if heard.send(Heard::Wrote).is_err() {
                            return;
                        }
                    }
                }
            }
            let code = child.wait().map_or(1, |s| s.exit_code());
            let _ = heard.send(Heard::Ended(code));
        })
        .map_err(|e| format!("no thread to read it: {e}"))?;
    Ok(Running {
        master: pair.master,
        killer,
        writer,
    })
}

/// Without the `terminal` feature nothing runs.
#[cfg(not(feature = "terminal"))]
pub(crate) fn spawn(_: &Program, _: &Screen, _: StreamSender<Heard>) -> Result<Running, String> {
    Err("this build runs no programs: it was made without the terminal feature".to_owned())
}

/// Whether `name` is a program on `$PATH`, or a path to one.
pub(crate) fn installed(name: &str) -> bool {
    if name.contains('/') {
        return std::path::Path::new(name).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
}

/// The bytes a terminal sends for `key`. `app_cursor` is a program's
/// application cursor mode, where arrows send `ESC O`.
pub(crate) fn key_bytes(key: &KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let alt = key.mods.contains(Mods::ALT);
    let ctrl = key.mods.contains(Mods::CTRL);
    let arrow = |c: u8| {
        if app_cursor {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    let mut bytes = match key.code {
        KeyCode::Char(c) if ctrl => {
            let lower = c.to_ascii_lowercase();
            match lower {
                'a'..='z' => vec![lower as u8 - b'a' + 1],
                ' ' | '@' | '2' => vec![0],
                '[' | '3' => vec![0x1b],
                '\\' | '4' => vec![0x1c],
                ']' | '5' => vec![0x1d],
                '^' | '6' => vec![0x1e],
                '_' | '7' | '/' => vec![0x1f],
                _ => return None,
            }
        }
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Esc => vec![0x1b],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::Up => arrow(b'A'),
        KeyCode::Down => arrow(b'B'),
        KeyCode::Right => arrow(b'C'),
        KeyCode::Left => arrow(b'D'),
        KeyCode::Home => arrow(b'H'),
        KeyCode::End => arrow(b'F'),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::F(n @ 1..=4) => vec![0x1b, b'O', b'P' + n - 1],
        KeyCode::F(n) => {
            let code = match n {
                5 => 15,
                6 => 17,
                7 => 18,
                8 => 19,
                9 => 20,
                10 => 21,
                11 => 23,
                12 => 24,
                _ => return None,
            };
            format!("\x1b[{code}~").into_bytes()
        }
    };
    if alt {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

/// `text` pasted, wrapped in the brackets a program that asked for them
/// knows a paste by.
pub(crate) fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.as_bytes().to_vec()
    }
}
