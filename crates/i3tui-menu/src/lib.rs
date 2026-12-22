//! i3tui-menu: a dmenu replacement with rofi's modes, run in a terminal.
//!
//! The choices come on stdin, one a line, and the one picked goes out on
//! stdout: exit code 0 when something is picked, 1 on Esc. `-show` and
//! `-modi` switch modes as rofi's do: `dmenu` (stdin), `run` (the
//! programs on `$PATH`) and `window` (i3 or sway's windows, a seam for
//! now). Matching is the finders' own, fzf's extended search, the
//! letters matched lit. Ctrl+O slides a drawer over the list, with
//! the installed programs, i3tui's programs, snippets and the history.
//! See docs/examples/menu.md.
//!
//! The binary is [`main`] in `src/main.rs`; this library is its parts,
//! so the tests run the menu in the app's test terminal.
#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "tests write as they like")
)]

pub mod args;
pub mod config;
pub mod desktop;
pub mod drawer;
pub mod fdc3;
pub mod history;
pub mod matching;
pub mod menu;
pub mod mode;
pub mod places;
pub mod tabs;
#[cfg(unix)]
pub mod tty;
#[cfg(feature = "window")]
pub mod window;

use std::io::{Read, Write};

use i3tui_app::{App, Builder};

use i3tui_runtime::launch;

use crate::args::{Args, ModeName};
use crate::drawer::Act;
use crate::history::{Origin, Past, Record};
use crate::menu::{Answer, Frame, Listed, Outcome, Setup};
use crate::mode::{Dmenu, Mode, Picked, Run};

/// The exit code when something is picked.
pub const PICKED: u8 = 0;
/// The exit code on Esc, or when the menu ended with nothing picked.
pub const CANCELLED: u8 = 1;
/// The exit code when it couldn't run, or a pick couldn't be done.
pub const FAILED: u8 = 2;

/// The modes `names` asks for, in order, dmenu's lines read from
/// `stdin` (only when dmenu is among them).
///
/// # Errors
///
/// stdin couldn't be read, or a mode isn't there to have.
pub fn modes(names: &[ModeName], stdin: impl Read) -> Result<Vec<Box<dyn Mode>>, String> {
    let mut stdin = Some(stdin);
    names
        .iter()
        .map(|name| -> Result<Box<dyn Mode>, String> {
            match name {
                ModeName::Dmenu => {
                    let input = stdin.take().ok_or("dmenu twice")?;
                    let lines = Dmenu::read(input).map_err(|why| format!("stdin: {why}"))?;
                    Ok(Box::new(lines))
                }
                ModeName::Run => Ok(Box::new(Run::new())),
                ModeName::Window => window_mode(),
            }
        })
        .collect()
}

/// The window mode, over the running i3 or sway.
#[cfg(all(feature = "window", unix))]
fn window_mode() -> Result<Box<dyn Mode>, String> {
    Ok(Box::new(window::WindowMode::new(window::I3::connect()?)))
}

/// The window mode isn't built in.
#[cfg(not(all(feature = "window", unix)))]
fn window_mode() -> Result<Box<dyn Mode>, String> {
    Err("built without the window mode (the `window` feature)".to_owned())
}

/// What the menu shows: each mode's items read, and the flags.
///
/// # Errors
///
/// A mode's items couldn't be read.
pub fn setup(args: &Args, modes: &mut [Box<dyn Mode>], start: usize) -> Result<Setup, String> {
    let listed = modes
        .iter_mut()
        .map(|mode| {
            Ok(Listed {
                name: mode.name().to_owned(),
                items: mode
                    .items()
                    .map_err(|why| format!("{}: {why}", mode.name()))?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Setup {
        modes: listed,
        start,
        prompt: args.prompt.clone(),
        frame: Frame {
            lines: args.lines,
            centred: args.centred,
            bottom: args.bottom,
        },
        insensitive: args.insensitive,
        drawer: Vec::new(),
    })
}

/// The run mode's programs in `setup` put in frecency order: those
/// picked often and lately first, by the `past` picks, as of `now`.
pub fn rank(setup: &mut Setup, past: &[Past], now: u64) {
    let scores = history::frecency(past, now);
    for listed in &mut setup.modes {
        if listed.name == ModeName::Run.as_str() {
            history::rank(&mut listed.items, &scores);
        }
    }
}

/// What the history keeps of `outcome`: a dmenu line or a run command
/// picked, or the drawer row's record. Nothing for a window.
#[must_use]
pub fn remembered(outcome: Option<&Outcome>, modes: &[Box<dyn Mode>]) -> Option<Record> {
    match outcome? {
        Outcome::Picked { mode, choice } => {
            let origin = match modes.get(*mode)?.name() {
                "dmenu" => Origin::Dmenu,
                "run" => Origin::Run,
                _ => return None,
            };
            let text = choice.text().trim();
            (!text.is_empty()).then(|| Record {
                origin,
                text: text.to_owned(),
            })
        }
        Outcome::Drawer(entry) => entry.record.clone(),
        Outcome::Cancelled => None,
    }
}

/// The app to run, and where its answer will be. `theme` is one of
/// i3tui's built-in themes; one it hasn't is left out, said on `err`.
pub fn builder(setup: Setup, theme: Option<&str>, err: &mut impl Write) -> (Builder, Answer) {
    let (root, answer) = menu::root(setup);
    let mut builder = App::builder().root(root).name("i3tui-menu");
    if let Some(theme) = theme {
        if i3tui_theme::Theme::named(theme).is_some() {
            builder = builder.theme(theme);
        } else {
            let _ = writeln!(
                err,
                "i3tui-menu: no built-in theme {theme:?}: {}",
                i3tui_theme::THEMES.join(", ")
            );
        }
    }
    (builder, answer)
}

/// Does what the menu's `outcome` asks of its mode: the answer printed
/// on `out`, a program run. The exit code: [`PICKED`], [`CANCELLED`]
/// (Esc, or no outcome), or [`FAILED`] with why on `err`.
pub fn finish(
    outcome: Option<Outcome>,
    modes: &mut [Box<dyn Mode>],
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let picked = match outcome {
        Some(Outcome::Picked { mode, choice }) => {
            let Some(mode) = modes.get_mut(mode) else {
                return CANCELLED;
            };
            mode.pick(&choice)
        }
        Some(Outcome::Drawer(entry)) => match entry.act {
            Act::Print(text) => Ok(Picked::Print(text)),
            Act::Launch(program) => launch(&program)
                .map(|()| Picked::Done)
                .map_err(|why| format!("{}: {why}", entry.label)),
            Act::Open { app, start, socket } => {
                fdc3::open(socket.as_deref(), &app, start.as_ref()).map(|()| Picked::Done)
            }
            Act::Raise {
                app,
                intent,
                kind,
                with,
                socket,
            } => {
                fdc3::raise(socket.as_deref(), (&app, &intent), &kind, &with).map(|()| Picked::Done)
            }
            Act::Channel { id, with, socket } if with.is_empty() => {
                let _ = socket;
                Ok(Picked::Print(id))
            }
            Act::Channel { id, with, socket } => {
                fdc3::broadcast(socket.as_deref(), &id, &with).map(|()| Picked::Done)
            }
        },
        Some(Outcome::Cancelled) | None => return CANCELLED,
    };
    let done = match picked {
        Ok(Picked::Print(text)) => writeln!(out, "{text}")
            .and_then(|()| out.flush())
            .map_err(|why| format!("stdout: {why}")),
        Ok(Picked::Done) => Ok(()),
        Err(why) => Err(why),
    };
    match done {
        Ok(()) => PICKED,
        Err(why) => {
            let _ = writeln!(err, "i3tui-menu: {why}");
            FAILED
        }
    }
}
