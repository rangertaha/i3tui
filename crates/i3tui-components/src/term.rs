//! What a Terminal and an Editor's program share: a screen that reads
//! what a program writes as a VT100 would, the pseudo-terminal the
//! program runs in, and keys as the bytes a terminal sends. One of each,
//! so a fix lands once.
//!
//! A program is a path and its arguments, never a line for a shell to
//! read, so nothing typed or read is ever run as a command.

use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};

use i3tui_kernel::{KeyCode, KeyEvent, Mods, StreamSender};

/// What a program asked for as it wrote: a title, the bell.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    pub(crate) title: Option<String>,
    pub(crate) bell: bool,
    /// The colours it answers a program's asking with: the theme's.
    pub(crate) colours: Option<Colours>,
    /// Answers for the program, written back to it and emptied after
    /// each read: at most what one read of 8 KiB asked for.
    pub(crate) replies: Vec<u8>,
}

/// The colours a program asking its terminal is told (OSC 10, 11 and 4):
/// its text and ground, and the sixteen named ones, as the theme draws
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Colours {
    pub(crate) text: (u8, u8, u8),
    pub(crate) ground: (u8, u8, u8),
    pub(crate) named: [(u8, u8, u8); 16],
}

impl Asked {
    /// Answers an OSC asking for a colour: `10` text, `11` ground, `4;N`
    /// a named one, each with `?` for what's asked.
    fn answer(&mut self, params: &[&[u8]]) {
        let Some(colours) = self.colours else {
            return;
        };
        let rgb =
            |(r, g, b): (u8, u8, u8)| format!("rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}");
        match params {
            [b"10", b"?"] => self.reply(&format!("\x1b]10;{}\x1b\\", rgb(colours.text))),
            [b"11", b"?"] => self.reply(&format!("\x1b]11;{}\x1b\\", rgb(colours.ground))),
            [b"4", pairs @ ..] => {
                for pair in pairs.chunks(2) {
                    let [n, b"?"] = pair else { continue };
                    let Some(n) = std::str::from_utf8(n)
                        .ok()
                        .and_then(|n| n.parse::<usize>().ok())
                    else {
                        continue;
                    };
                    if let Some(&c) = colours.named.get(n) {
                        self.reply(&format!("\x1b]4;{n};{}\x1b\\", rgb(c)));
                    }
                }
            }
            _ => {}
        }
    }

    fn reply(&mut self, text: &str) {
        self.replies.extend_from_slice(text.as_bytes());
    }
}

impl vt100::Callbacks for Asked {
    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        self.answer(params);
    }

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
    /// As many as the code or the config gives.
    pub(crate) args: Vec<String>,
    pub(crate) cwd: Option<PathBuf>,
    /// As many as the code or the config gives.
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

    /// It run as root through `sudo -A`, the password, when sudo wants
    /// one, from the program at `askpass`.
    pub(crate) fn as_root(&self, askpass: &std::path::Path) -> Self {
        let mut args = vec!["-A".to_owned(), "--".to_owned(), self.command.clone()];
        args.extend(self.args.iter().cloned());
        let mut env = self.env.clone();
        env.push((
            "SUDO_ASKPASS".to_owned(),
            askpass.to_string_lossy().into_owned(),
        ));
        Self {
            command: "sudo".to_owned(),
            args,
            cwd: self.cwd.clone(),
            env,
        }
    }
}

/// What the reading thread says.
#[cfg_attr(not(feature = "terminal"), allow(dead_code))]
pub(crate) enum Heard {
    /// The program wrote, and the screen has it.
    Wrote(u32),
    /// The program ended, with its exit code. Both say which run it was,
    /// so the last program's end isn't taken for the next one's.
    Ended(u32, u32),
    /// Sudo, running it as root, asks for the password.
    Asked,
    /// The program, linked, said something.
    #[cfg_attr(not(all(unix, feature = "terminal")), allow(dead_code))]
    Linked(i3tui_link::Message),
}

/// How many writes, a key or a paste each, wait for a program that isn't
/// reading. Those after are dropped, as a terminal's full buffer does.
#[cfg(feature = "terminal")]
const WAITING: usize = 1024;

/// A program running in a pseudo-terminal: what resizes it, types into
/// it and stops it. It owns the program's process group the way the
/// runtime's units do, so dropping it, with the view or without its
/// effects run, ends the program and all it started.
#[cfg_attr(not(feature = "terminal"), allow(dead_code))]
pub(crate) struct Running {
    #[cfg(feature = "terminal")]
    master: Box<dyn portable_pty::MasterPty + Send>,
    /// Held for its drop, which ends the program's process group.
    #[cfg(feature = "terminal")]
    _child: i3tui_runtime::OwnedChild,
    /// To the thread that writes to it. A program that doesn't read holds
    /// up that thread, not the app. At most [`WAITING`] writes wait.
    writer: SyncSender<Vec<u8>>,
}

#[cfg_attr(
    not(feature = "terminal"),
    allow(clippy::unused_self, reason = "nothing runs without the terminal")
)]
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
        let _ = self.writer.try_send(bytes.to_vec());
    }
}

/// Starts `program` in a pseudo-terminal the screen's size, through the
/// runtime's one process starter. What it writes goes to `screen` on a
/// thread of its own, and `heard` is told.
#[cfg(feature = "terminal")]
pub(crate) fn spawn(
    program: &Program,
    screen: &Screen,
    heard: StreamSender<Heard>,
    run: u32,
) -> Result<Running, String> {
    use std::io::{Read, Write};

    let (rows, cols) = lock(screen).screen().size();
    let mut started = i3tui_runtime::Program::new(&program.command).args(program.args.clone());
    started.cwd.clone_from(&program.cwd);
    started.env.clone_from(&program.env);
    let i3tui_runtime::Pty {
        child,
        master,
        mut reader,
        writer: mut input,
    } = i3tui_runtime::start_pty(&started, rows.get(), cols.get()).map_err(|e| e.to_string())?;
    let exit = child.watch();
    let screen = Arc::clone(screen);
    let (writer, typed) = std::sync::mpsc::sync_channel::<Vec<u8>>(WAITING);
    std::thread::Builder::new()
        .name("i3tui-terminal-input".to_owned())
        .spawn(move || {
            // Ends with the program, or once nothing is left to type.
            for bytes in typed {
                if input
                    .write_all(&bytes)
                    .and_then(|()| input.flush())
                    .is_err()
                {
                    break;
                }
            }
        })
        .map_err(|e| format!("no thread to write to it: {e}"))?;
    let answering = writer.clone();
    std::thread::Builder::new()
        .name("i3tui-terminal".to_owned())
        .spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let replies = {
                            let mut parser = lock(&screen);
                            parser.process(&buf[..n]);
                            std::mem::take(&mut parser.callbacks_mut().replies)
                        };
                        if !replies.is_empty() {
                            let _ = answering.try_send(replies);
                        }
                        if heard.send(Heard::Wrote(run)).is_err() {
                            return;
                        }
                    }
                }
            }
            // Read to the end first, so its last output shows before its
            // exit does. A program that shut its terminal and kept
            // running is waited on till its Terminal goes, which ends it.
            let code = loop {
                if let Some(exit) = exit.wait(std::time::Duration::from_secs(1)) {
                    break exit.code.map_or(1, |c| u32::try_from(c).unwrap_or(1));
                }
            };
            let _ = heard.send(Heard::Ended(run, code));
        })
        .map_err(|e| format!("no thread to read it: {e}"))?;
    Ok(Running {
        master,
        _child: child,
        writer,
    })
}

/// Without the `terminal` feature nothing runs.
#[cfg(not(feature = "terminal"))]
pub(crate) fn spawn(
    _: &Program,
    _: &Screen,
    _: StreamSender<Heard>,
    _: u32,
) -> Result<Running, String> {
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

/// The bytes a terminal sends for `key`, as xterm sends them.
/// `app_cursor` is a program's application cursor mode, where arrows send
/// `ESC O`. A key that isn't a character, held with Shift, Alt or Ctrl,
/// says so in xterm's modifier number, `1` and Shift `1`, Alt `2`, Ctrl
/// `4` added: Ctrl+Left is `ESC [1;5D`, Shift+Delete `ESC [3;2~`. Alt
/// with a character puts `ESC` before it.
pub(crate) fn key_bytes(key: &KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let alt = key.mods.contains(Mods::ALT);
    let ctrl = key.mods.contains(Mods::CTRL);
    let shift = key.mods.contains(Mods::SHIFT);
    let modifier = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    // A key ending in a letter: `ESC [1;m X` held, else `ESC [X`, or
    // `ESC O X` where `ss3` says.
    let lettered = |c: u8, ss3: bool| {
        if modifier > 1 {
            format!("\x1b[1;{modifier}{}", char::from(c)).into_bytes()
        } else if ss3 {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    // A key ending in `~`: `ESC [n;m~` held, else `ESC [n~`.
    let tilde = |n: u8| {
        if modifier > 1 {
            format!("\x1b[{n};{modifier}~").into_bytes()
        } else {
            format!("\x1b[{n}~").into_bytes()
        }
    };
    let bytes = match key.code {
        KeyCode::Char(c) if ctrl => {
            let lower = c.to_ascii_lowercase();
            let mut bytes = match lower {
                'a'..='z' => vec![lower as u8 - b'a' + 1],
                ' ' | '@' | '2' => vec![0],
                '[' | '3' => vec![0x1b],
                '\\' | '4' => vec![0x1c],
                ']' | '5' => vec![0x1d],
                '^' | '6' => vec![0x1e],
                '_' | '7' | '/' => vec![0x1f],
                _ => return None,
            };
            if alt {
                bytes.insert(0, 0x1b);
            }
            bytes
        }
        KeyCode::Char(_) | KeyCode::Enter | KeyCode::Esc | KeyCode::Tab | KeyCode::Backspace => {
            let mut bytes = match key.code {
                KeyCode::Char(c) => c.to_string().into_bytes(),
                KeyCode::Enter => vec![b'\r'],
                KeyCode::Esc => vec![0x1b],
                KeyCode::Tab => vec![b'\t'],
                _ => vec![0x7f],
            };
            if alt {
                bytes.insert(0, 0x1b);
            }
            bytes
        }
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Up => lettered(b'A', app_cursor),
        KeyCode::Down => lettered(b'B', app_cursor),
        KeyCode::Right => lettered(b'C', app_cursor),
        KeyCode::Left => lettered(b'D', app_cursor),
        KeyCode::Home => lettered(b'H', app_cursor),
        KeyCode::End => lettered(b'F', app_cursor),
        KeyCode::Insert => tilde(2),
        KeyCode::Delete => tilde(3),
        KeyCode::PageUp => tilde(5),
        KeyCode::PageDown => tilde(6),
        KeyCode::F(n @ 1..=4) => lettered(b'P' + n - 1, true),
        KeyCode::F(n) => tilde(match n {
            5 => 15,
            6 => 17,
            7 => 18,
            8 => 19,
            9 => 20,
            10 => 21,
            11 => 23,
            12 => 24,
            _ => return None,
        }),
    };
    Some(bytes)
}

/// What ends a bracketed paste.
const PASTE_END: &str = "\x1b[201~";

/// `text` pasted, wrapped in the brackets a program that asked for them
/// knows a paste by. An end bracket in the text itself is left out: past
/// it the rest would be typed, and a shell would run it.
pub(crate) fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        let mut text = text.to_owned();
        // Again, as one taken out can leave another where it was.
        while text.contains(PASTE_END) {
            text = text.replace(PASTE_END, "");
        }
        format!("\x1b[200~{text}{PASTE_END}").into_bytes()
    } else {
        text.as_bytes().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use i3tui_kernel::{KeyCode, KeyEvent, Mods};

    use super::{key_bytes, paste_bytes};

    fn sent(code: KeyCode, mods: Mods) -> Vec<u8> {
        key_bytes(&KeyEvent::new(code, mods), false).unwrap_or_default()
    }

    #[test]
    fn a_paste_can_t_end_its_own_brackets() {
        let sly = "ls\x1b[2\x1b[201~01~; rm x\x1b[201~\r";
        let sent = paste_bytes(sly, true);
        assert_eq!(sent, b"\x1b[200~ls; rm x\r\x1b[201~");
        assert_eq!(paste_bytes("ls", false), b"ls");
    }

    #[test]
    fn keys_held_with_a_modifier_send_xterm_s_number() {
        assert_eq!(sent(KeyCode::Left, Mods::CTRL), b"\x1b[1;5D");
        assert_eq!(sent(KeyCode::Up, Mods::SHIFT), b"\x1b[1;2A");
        assert_eq!(sent(KeyCode::Right, Mods::ALT), b"\x1b[1;3C");
        assert_eq!(sent(KeyCode::Home, Mods::CTRL | Mods::SHIFT), b"\x1b[1;6H");
        assert_eq!(sent(KeyCode::Delete, Mods::CTRL), b"\x1b[3;5~");
        assert_eq!(sent(KeyCode::PageUp, Mods::SHIFT), b"\x1b[5;2~");
        assert_eq!(sent(KeyCode::F(5), Mods::SHIFT), b"\x1b[15;2~");
        assert_eq!(sent(KeyCode::F(1), Mods::CTRL), b"\x1b[1;5P");
    }

    #[test]
    fn keys_alone_send_what_they_always_did() {
        assert_eq!(sent(KeyCode::Left, Mods::NONE), b"\x1b[D");
        assert_eq!(
            key_bytes(&KeyEvent::new(KeyCode::Up, Mods::NONE), true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(sent(KeyCode::Delete, Mods::NONE), b"\x1b[3~");
        assert_eq!(sent(KeyCode::Insert, Mods::NONE), b"\x1b[2~");
        assert_eq!(sent(KeyCode::Insert, Mods::SHIFT), b"\x1b[2;2~");
        assert_eq!(sent(KeyCode::F(2), Mods::NONE), b"\x1bOQ");
        assert_eq!(sent(KeyCode::F(12), Mods::NONE), b"\x1b[24~");
    }

    #[test]
    fn alt_with_a_character_puts_esc_before_it() {
        assert_eq!(sent(KeyCode::Char('b'), Mods::ALT), b"\x1bb");
        assert_eq!(
            sent(KeyCode::Char('w'), Mods::ALT | Mods::CTRL),
            b"\x1b\x17"
        );
        assert_eq!(sent(KeyCode::Backspace, Mods::ALT), b"\x1b\x7f");
        assert_eq!(sent(KeyCode::Char('c'), Mods::CTRL), b"\x03");
    }
}
