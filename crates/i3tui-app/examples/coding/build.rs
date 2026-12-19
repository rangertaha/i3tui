//! The build: `cargo build` or `make` in the root, run off the UI thread.
//! Its output goes to the log a line at a time with the time in front,
//! so the Log view can read each line's time and level.

use std::io::{self, BufRead as _, BufReader, PipeWriter, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use i3tui_kernel::Sender;

/// How a build ended, posted to the app.
pub(crate) struct Built {
    pub(crate) what: String,
    pub(crate) ok: bool,
    pub(crate) secs: f64,
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
}

/// The build `root` has: cargo for a crate, make for a Makefile.
pub(crate) fn command(root: &Path) -> Option<(&'static str, &'static [&'static str])> {
    if root.join("Cargo.toml").is_file() {
        Some(("cargo", &["build"]))
    } else if root.join("Makefile").is_file() || root.join("makefile").is_file() {
        Some(("make", &[]))
    } else {
        None
    }
}

/// The time now, as the log's lines start.
fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// Runs `program` with `args` in `root`, writing its output to `log`,
/// and posts a [`Built`] when it ends.
pub(crate) fn run(root: &Path, program: &str, args: &[&str], mut log: PipeWriter, done: &Sender) {
    let what = std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    let started = Instant::now();
    let mut built = Built {
        what: what.clone(),
        ok: false,
        secs: 0.0,
        errors: 0,
        warnings: 0,
    };
    let _ = writeln!(log, "{} INFO $ {what}", now());
    match spawn(root, program, args) {
        Ok((mut child, out)) => {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let head = line.trim_start();
                if head.starts_with("error") {
                    built.errors += 1;
                } else if head.starts_with("warning") {
                    built.warnings += 1;
                }
                if writeln!(log, "{} {line}", now()).is_err() {
                    break;
                }
            }
            built.ok = child.wait().is_ok_and(|status| status.success());
        }
        Err(why) => {
            let _ = writeln!(log, "{} ERROR {program} didn't start: {why}", now());
        }
    }
    built.secs = started.elapsed().as_secs_f64();
    let end = if built.ok {
        "INFO finished"
    } else {
        "ERROR failed"
    };
    let _ = writeln!(log, "{} {end} in {:.1}s", now(), built.secs);
    done.post(Box::new(built));
}

/// The build started, its output and errors on one pipe.
fn spawn(
    root: &Path,
    program: &str,
    args: &[&str],
) -> io::Result<(std::process::Child, io::PipeReader)> {
    let (reader, writer) = io::pipe()?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .env("CARGO_TERM_COLOR", "never")
        .stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer);
    let child = command.spawn()?;
    // The command holds the pipe's write end: dropped, the read ends when
    // the build does.
    drop(command);
    Ok((child, reader))
}
