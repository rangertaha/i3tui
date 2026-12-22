//! `i3tui-fdc3`: the desktop-wide FDC3 agent, or one request of it.

use std::process::ExitCode;

#[cfg(unix)]
fn main() -> ExitCode {
    let run = i3tui_fdc3_agent::cli::parse(std::env::args().skip(1))
        .and_then(|args| i3tui_fdc3_agent::cli::run(&args));
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("i3tui-fdc3: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("i3tui-fdc3: the agent's socket needs a unix system");
    ExitCode::FAILURE
}
