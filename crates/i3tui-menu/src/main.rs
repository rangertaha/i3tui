//! i3tui-menu: dmenu's contract, rofi's modes, in a terminal. See the
//! library's docs and docs/examples/menu.md.

use std::io::{self, IsTerminal as _, Write as _};
use std::process::ExitCode;

use i3tui_menu::args::{self, Args, Command, USAGE};
use i3tui_menu::config::Config;
use i3tui_menu::history;
use i3tui_menu::places::Places;
use i3tui_menu::tabs::Sources;
use i3tui_menu::{FAILED, PICKED, builder, finish, modes, rank, remembered, setup};

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(why) => {
            let _ = writeln!(io::stderr(), "i3tui-menu: {why}");
            ExitCode::from(FAILED)
        }
    }
}

/// Reads the flags and stdin, runs the menu on the terminal, then does
/// what was picked.
fn run() -> Result<u8, String> {
    let args = match args::parse(std::env::args_os().skip(1))? {
        Command::Menu(args) => args,
        Command::Help => {
            print!("{USAGE}");
            return Ok(0);
        }
        Command::Version => {
            println!("i3tui-menu {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
    };
    let (names, start) = args::modes(&args, io::stdin().is_terminal());
    let mut modes = modes(&names, io::stdin().lock())?;
    let mut setup = setup(&args, &mut modes, start)?;
    let places = Places::from_env();
    let kept = places.history();
    let past = kept.as_deref().map(history::read).unwrap_or_default();
    let now = now();
    rank(&mut setup, &past, now);
    setup.drawer = Sources::read(&places, config(&args, &places)?, past).tabs();
    let mut tty = take_terminal()?;
    let (builder, answer) = builder(setup, args.theme.as_deref(), &mut io::stderr());
    #[cfg(unix)]
    i3tui_menu::tty::push_title(&args.title);
    let ran = builder.run();
    #[cfg(unix)]
    i3tui_menu::tty::pop_title();
    ran.map_err(|why| why.to_string())?;
    let outcome = answer.take();
    let record = remembered(outcome.as_ref(), &modes);
    let code = finish(outcome, &mut modes, tty.answer(), &mut io::stderr());
    if code == PICKED
        && let (Some(record), Some(kept)) = (record, kept)
        && let Err(why) = history::add(&kept, &record, now)
    {
        let _ = writeln!(io::stderr(), "i3tui-menu: {}: {why}", kept.display());
    }
    Ok(code)
}

/// The config `-config` names, else the default one. A default one
/// that doesn't read is said on stderr and left out, so the menu still
/// opens; one named that doesn't is an error.
fn config(args: &Args, places: &Places) -> Result<Config, String> {
    match Config::load(args.config.as_deref(), places) {
        Ok(config) => Ok(config),
        Err(why) if args.config.is_some() => Err(why),
        Err(why) => {
            let _ = writeln!(io::stderr(), "i3tui-menu: {why}");
            Ok(Config::default())
        }
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(unix)]
fn take_terminal() -> Result<i3tui_menu::tty::Tty, String> {
    i3tui_menu::tty::Tty::take().map_err(|why| why.to_string())
}

/// Elsewhere stdin and stdout must be the terminal already.
#[cfg(not(unix))]
fn take_terminal() -> Result<Stdout, String> {
    Ok(Stdout(io::stdout()))
}

#[cfg(not(unix))]
struct Stdout(io::Stdout);

#[cfg(not(unix))]
impl Stdout {
    fn answer(&mut self) -> &mut io::Stdout {
        &mut self.0
    }
}
