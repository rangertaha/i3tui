//! The drawer's tabs, read as the menu starts: the installed programs,
//! i3tui's programs, the config's snippets, and the history.

use std::collections::HashSet;
use std::path::Path;

use i3tui_core::config::Bin;
use i3tui_runtime::Program;

use crate::config::Config;
use crate::desktop::{self, App};
use crate::drawer::{Act, Entry, Tab};
use crate::history::{Origin, Past, Record};
use crate::mode::{Choice, Mode as _, Run};
use crate::places::Places;

/// What the tabs are made from.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// The applications, from their .desktop files.
    pub apps: Vec<App>,
    /// The programs on `$PATH`, sorted.
    pub path: Vec<String>,
    /// i3tui's programs, by name.
    pub programs: Vec<i3tui_tiles::programs::Program>,
    /// The config file's.
    pub config: Config,
    /// The past picks, oldest first.
    pub past: Vec<Past>,
    /// The shells' commands, the latest first.
    pub shell: Vec<String>,
    /// The FDC3 app directory's apps.
    pub directory: i3tui_fdc3::Directory,
    /// The FDC3 agent's user channels, none when no agent answers.
    pub channels: Option<Vec<crate::fdc3::Channel>>,
    /// The agent's socket.
    pub socket: Option<std::path::PathBuf>,
}

impl Sources {
    /// Everything the tabs list, read from `places`, with `config` and
    /// the `past` picks.
    #[must_use]
    pub fn read(places: &Places, config: Config, past: Vec<Past>) -> Self {
        let mut run = Run::with_path(places.path.clone());
        Self {
            apps: desktop::apps(&places.applications()),
            path: run.items().unwrap_or_default(),
            programs: programs(places.beside.clone(), &config.programs),
            shell: crate::history::shells(
                places.zsh_history().as_deref(),
                places.bash_history().as_deref(),
            ),
            directory: crate::fdc3::directory(places),
            channels: crate::fdc3::channels(places.fdc3.as_deref()),
            socket: places.fdc3.clone(),
            config,
            past,
        }
    }

    /// The tabs: programs, i3tui's, snippets, history, and FDC3's apps,
    /// intents and channels.
    #[must_use]
    pub fn tabs(&self) -> Vec<Tab> {
        vec![
            Tab::new(
                "Programs",
                self.installed(),
                "no applications found, nor programs on $PATH",
            ),
            Tab::new(
                "i3tui",
                self.programs.iter().map(program_entry).collect(),
                "no programs: put them in bin/ beside i3tui-menu, or name folders in [menu] programs",
            ),
            Tab::new(
                "Snippets",
                self.snippets(),
                "no snippets: add name = \"text\" lines under [snippets] in config.toml",
            ),
            Tab::new("History", self.history(), "nothing picked yet"),
            crate::fdc3::apps_tab(&self.directory, self.socket.as_deref()),
            crate::fdc3::intents_tab(&self.directory, self.socket.as_deref()),
            crate::fdc3::channels_tab(self.channels.as_deref(), self.socket.as_deref()),
        ]
    }

    /// The applications, then the programs on `$PATH` no application
    /// starts.
    fn installed(&self) -> Vec<Entry> {
        let started: HashSet<&str> = self
            .apps
            .iter()
            .filter_map(|app| app.argv.first())
            .map(|program| {
                Path::new(program)
                    .file_name()
                    .map_or("", |n| n.to_str().unwrap_or(""))
            })
            .collect();
        let apps = self.apps.iter().map(app_entry);
        let path = self
            .path
            .iter()
            .filter(|name| !started.contains(name.as_str()))
            .map(|name| run_entry(name, ""));
        apps.chain(path).collect()
    }

    fn snippets(&self) -> Vec<Entry> {
        self.config
            .snippets
            .iter()
            .map(|(name, text)| Entry {
                label: name.clone(),
                detail: text.lines().next().unwrap_or("").to_owned(),
                act: Act::Print(text.clone()),
                record: Some(Record {
                    origin: Origin::Snippet,
                    text: name.clone(),
                }),
            })
            .collect()
    }

    /// The past picks, the latest first, then the shells' commands not
    /// among them. A pick whose snippet, application or program is gone
    /// is left out.
    fn history(&self) -> Vec<Entry> {
        let recent = crate::history::recent(&self.past);
        let mut out: Vec<Entry> = recent.iter().filter_map(|r| self.again(r)).collect();
        let ran: HashSet<&str> = recent
            .iter()
            .filter(|r| r.origin == Origin::Run)
            .map(|r| r.text.as_str())
            .collect();
        out.extend(
            self.shell
                .iter()
                .filter(|command| !ran.contains(command.as_str()))
                .map(|command| run_entry(command, "shell")),
        );
        out
    }

    /// What picking `record` again does, its origin beside it.
    fn again(&self, record: &Record) -> Option<Entry> {
        let text = &record.text;
        let mut entry = match record.origin {
            Origin::Dmenu => print_entry(record, text.clone()),
            Origin::Snippet => print_entry(record, self.config.snippet(text)?.to_owned()),
            Origin::Run => run_entry(text, ""),
            Origin::App => app_entry(self.apps.iter().find(|app| &app.name == text)?),
            Origin::Program => program_entry(self.programs.iter().find(|p| &p.name == text)?),
        };
        record.origin.as_str().clone_into(&mut entry.detail);
        Some(entry)
    }
}

/// i3tui's programs: those in the `bin/` folder `beside` the app, then
/// those in the config's folders, by i3tui's own finder.
#[must_use]
pub fn programs(
    beside: Option<std::path::PathBuf>,
    more: &[std::path::PathBuf],
) -> Vec<i3tui_tiles::programs::Program> {
    let more: Vec<Bin> = more
        .iter()
        .map(|folder| Bin {
            folder: folder.clone(),
            sudo: false,
        })
        .collect();
    let folders = i3tui_tiles::programs::folders(beside, &more);
    i3tui_tiles::programs::find(&folders, &[])
}

/// An application, started from its .desktop file's `Exec`.
fn app_entry(app: &App) -> Entry {
    let mut argv = app.argv.iter();
    let program = Program::new(argv.next().cloned().unwrap_or_default()).args(argv.cloned());
    Entry {
        label: app.name.clone(),
        detail: app.comment.clone(),
        act: Act::Launch(program),
        record: Some(Record {
            origin: Origin::App,
            text: app.name.clone(),
        }),
    }
}

/// `record` again, printing `text`.
fn print_entry(record: &Record, text: String) -> Entry {
    Entry {
        label: record.text.clone(),
        detail: String::new(),
        act: Act::Print(text),
        record: Some(record.clone()),
    }
}

/// A command line, run as the run mode runs it.
fn run_entry(command: &str, detail: &str) -> Entry {
    let program =
        Run::program(&Choice::Typed(command.to_owned())).unwrap_or_else(|| Program::new(command));
    Entry {
        label: command.to_owned(),
        detail: detail.to_owned(),
        act: Act::Launch(program),
        record: Some(Record {
            origin: Origin::Run,
            text: command.to_owned(),
        }),
    }
}

fn program_entry(program: &i3tui_tiles::programs::Program) -> Entry {
    let folder = program
        .path
        .parent()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default();
    Entry {
        label: program.name.clone(),
        detail: folder,
        act: Act::Launch(Program::new(program.path.to_string_lossy())),
        record: Some(Record {
            origin: Origin::Program,
            text: program.name.clone(),
        }),
    }
}
