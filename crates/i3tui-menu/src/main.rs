//! i3tui-menu: dmenu's contract, rofi's modes, in a terminal. See the
//! library's docs and docs/examples/menu.md.

use std::io::{self, IsTerminal as _, Write as _};
use std::process::ExitCode;

use i3tui_menu::args::{self, Command, USAGE};
use i3tui_menu::{FAILED, builder, finish, modes, setup};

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
    let setup = setup(&args, &mut modes, start)?;
    let mut tty = take_terminal()?;
    let (builder, answer) = builder(setup, args.theme.as_deref(), &mut io::stderr());
    #[cfg(unix)]
    i3tui_menu::tty::push_title(&args.title);
    let ran = builder.run();
    #[cfg(unix)]
    i3tui_menu::tty::pop_title();
    ran.map_err(|why| why.to_string())?;
    Ok(finish(
        answer.take(),
        &mut modes,
        tty.answer(),
        &mut io::stderr(),
    ))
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
