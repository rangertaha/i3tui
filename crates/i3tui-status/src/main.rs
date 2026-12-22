//! i3tui-status: i3status's job, for i3bar or a terminal. See the
//! library's docs and docs/examples/status.md.

use std::io::{self, Write as _};
use std::process::ExitCode;

use i3tui_status::args::{self, Command, USAGE};
use i3tui_status::blocks::{self, Env};
use i3tui_status::config::Config;
use i3tui_status::engine::{Engine, Handle};
use i3tui_status::protocol::{self, CONT_SIGNAL, STOP_SIGNAL};
use i3tui_status::{FAILED, bar, theme, tui};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            let _ = writeln!(io::stderr(), "i3tui-status: {why}");
            ExitCode::from(FAILED)
        }
    }
}

/// Reads the flags and the config, then feeds i3bar until it's gone or a
/// signal ends it, or shows the blocks in the terminal until `q`.
fn run() -> Result<(), String> {
    let args = match args::parse(std::env::args_os().skip(1))? {
        Command::Status(args) => args,
        Command::Help => {
            print!("{USAGE}");
            return Ok(());
        }
        Command::Version => {
            println!("i3tui-status {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
    };
    let config = Config::load(args.config.as_deref())?;
    let theme = theme(&config, args.theme.as_deref(), &mut io::stderr());
    let env = Env::system();
    let engine = Engine::new(blocks::build(&config.blocks, &env)?);
    env.runtime.launch();
    if args.tui {
        return tui::app(engine, &theme, env.runtime.clone())
            .run()
            .map_err(|why| why.to_string());
    }
    let handle = engine.handle();
    listen(&handle)?;
    let clicks = handle.clone();
    std::thread::spawn(move || protocol::read_clicks(io::stdin().lock(), &clicks));
    let ran = bar(engine, theme, io::stdout().lock());
    env.runtime.stop_all();
    match ran {
        // i3bar going away is how it ends.
        Err(why) if why.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other.map_err(|why| format!("stdout: {why}")),
    }
}

/// i3bar's stop and cont signals pause and resume the engine; the
/// signals to end end it, so the scripts it started stop too.
fn listen(handle: &Handle) -> Result<(), String> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let mut signals =
        signal_hook::iterator::Signals::new([STOP_SIGNAL, CONT_SIGNAL, SIGTERM, SIGINT, SIGHUP])
            .map_err(|why| format!("signals: {why}"))?;
    let handle = handle.clone();
    std::thread::spawn(move || {
        for signal in signals.forever() {
            match signal {
                STOP_SIGNAL => handle.pause(),
                CONT_SIGNAL => handle.resume(),
                _ => handle.end(),
            }
        }
    });
    Ok(())
}
