//! The app: what's open, what's shown, and the work it hands to threads.
//! Git, the search and the build run off the UI thread and post what
//! they found back here.

use std::io::{self, PipeWriter};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::thread;

use i3tui_components::editor::FileSaved;
use i3tui_components::{
    Diff, Editor, Input, InputKind, List, ListItem, LogView, Markdown, Terminal, Toast, Tree,
    use_toasts,
};
use i3tui_kernel::{Cx, Element, Handled, KeyCode, KeyEvent, Mods, component};
use i3tui_layout::use_breakpoint;
use i3tui_theme::Variant;

use super::build::{self, Built};
use super::files::{Changes, Node};
use super::git::{self, Found, Status};
use super::layout::{self, Last, Pane, Panes, View};

/// The folder the app is rooted at, canonical.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Root(pub Rc<PathBuf>);

/// The build log: its view, made once, and the pipe each build writes to.
struct Log {
    view: Element,
    pipe: Option<PipeWriter>,
}

impl Log {
    fn new() -> Self {
        match io::pipe() {
            Ok((reader, writer)) => Self {
                view: LogView::reader(reader).title("build").into(),
                pipe: Some(writer),
            },
            Err(why) => Self {
                view: LogView::new([format!("ERROR the log has no pipe: {why}")])
                    .title("build")
                    .into(),
                pipe: None,
            },
        }
    }
}

/// The app's root.
#[allow(
    clippy::too_many_lines,
    reason = "one screen's state, read top to bottom"
)]
pub(crate) fn ide(cx: &mut Cx, root: &Root) -> Element {
    let root = Rc::clone(&root.0);
    let bp = use_breakpoint(cx);
    let shown = cx.use_state(|| Pane::Files);
    let main = cx.use_state(|| Pane::Editor);
    let page = cx.use_state(|| Pane::Editor);
    let file = cx.use_state(|| None::<PathBuf>);
    // Bumped to ask git and the preview again.
    let fresh = cx.use_state(|| 0u64);
    // The pane focus goes to, and how many times it was asked.
    let aim = cx.use_state(|| (Pane::Files, 1u64));
    let query = cx.use_state(String::new);
    let toasts = use_toasts(cx);
    let sender = cx.sender();
    let repo = cx.use_memo((), {
        let root = Rc::clone(&root);
        move || git::is_repo(&root)
    });

    // What the threads posted. Kept in refs: the post renders this
    // already, a state set here would render it twice.
    let diff = cx.use_ref(|| None::<git::Diff>);
    if let Some(found) = cx.use_posted::<git::Diff>() {
        *diff.borrow_mut() = Some(found);
    }
    let status = cx.use_ref(|| None::<Status>);
    if let Some(found) = cx.use_posted::<Status>() {
        *status.borrow_mut() = Some(found);
    }
    let found = cx.use_ref(|| None::<Rc<Found>>);
    if let Some(hits) = cx.use_posted::<Found>() {
        *found.borrow_mut() = Some(Rc::new(hits));
    }
    let builds = cx.use_ref(|| (false, 0u64, None::<Built>));
    // How the last build went, for the bar.
    let last_build = cx.use_ref(|| Last::None);
    if let Some(built) = cx.use_posted::<Built>() {
        *last_build.borrow_mut() = if built.ok {
            Last::Passed(built.secs)
        } else {
            Last::Failed
        };
        let mut b = builds.borrow_mut();
        *b = (false, b.1 + 1, Some(built));
    }
    let log = cx.use_ref(Log::new);

    // A finished build says so, and the centre keeps it.
    let ended = builds.borrow().1;
    let said = builds.borrow_mut().2.take();
    cx.use_effect(ended, move |_| {
        if let Some(b) = said {
            let (text, variant) = if b.ok {
                let warned = match b.warnings {
                    0 => String::new(),
                    1 => ", 1 warning".to_owned(),
                    n => format!(", {n} warnings"),
                };
                (
                    format!("{} finished in {:.1}s{warned}", b.what, b.secs),
                    Variant::Success,
                )
            } else {
                (
                    format!("{} failed, {} errors", b.what, b.errors),
                    Variant::Danger,
                )
            };
            toasts.push(Toast::new(text).variant(variant).source("build"));
        }
    });

    // Git again for the file shown, and for the tree's marks.
    let picked = file.get();
    let round = fresh.get();
    cx.use_effect((picked.clone(), round), {
        let (root, sender) = (Rc::clone(&root), sender.clone());
        move |(picked, _): &(Option<PathBuf>, u64)| {
            let root = root.as_ref().clone();
            let picked = picked.clone();
            thread::spawn(move || {
                if let Some(path) = picked {
                    sender.post(Box::new(git::diff(&root, &path)));
                }
                sender.post(Box::new(git::status(&root)));
            });
        }
    });

    let choose = Rc::new(move |pane: Pane| {
        shown.set(pane);
        if pane.main() {
            main.set(pane);
        }
        if pane.page() {
            page.set(pane);
        }
        aim.update(|(to, n)| {
            *to = pane;
            *n += 1;
        });
    });
    let open: Rc<dyn Fn(PathBuf)> = {
        let choose = Rc::clone(&choose);
        Rc::new(move |path: PathBuf| {
            file.set(Some(path));
            choose(Pane::Editor);
        })
    };

    let changes = status.borrow().as_ref().map_or_else(
        || Rc::new(Changes::default()),
        |s| Rc::new(s.changes.clone()),
    );
    let branch = status.borrow().as_ref().and_then(|s| s.branch.clone());

    let tree = {
        let (notes, colours, open) = (Rc::clone(&changes), changes, Rc::clone(&open));
        Tree::new(Node::root(&root))
            .children(Node::children)
            .label(|node| node.name.clone())
            .branch(|node| node.dir)
            .note(move |node| notes.note(node))
            .node_variant(move |node| colours.variant(node))
            .on_activate(move |node| {
                if !node.dir {
                    open(node.path.clone());
                }
            })
            .title(folder_name(&root))
    };

    let search = {
        let (root, sender) = (Rc::clone(&root), sender.clone());
        Input::new(query.get())
            .kind(InputKind::Search)
            .placeholder("search the files, Enter")
            .on_change(move |text| query.set(text))
            .on_submit(move |text| {
                if text.trim().is_empty() {
                    return;
                }
                let (root, sender) = (root.as_ref().clone(), sender.clone());
                thread::spawn(move || sender.post(Box::new(git::grep(&root, &text, repo))));
            })
    };
    let results = results(found.borrow().clone(), &open);

    let editor = match &picked {
        Some(path) => Element::from(Editor::from_env(path))
            .key(path.to_string_lossy().into_owned())
            .on(move |_: &FileSaved| {
                fresh.update(|n| *n += 1);
                Handled::No
            }),
        None => layout::empty("editor", "Pick a file in the tree, Enter opens it here."),
    };
    let diff = diff_pane(&root, picked.as_deref(), diff.borrow().as_ref());
    let preview = cx.use_memo((picked.clone(), round), || preview(picked.as_deref()));
    let terminal = Terminal::new().cwd(root.as_ref().clone()).title(shell());

    let view = View {
        bp,
        shown: shown.get(),
        main: main.get(),
        page: page.get(),
        on_tab: Rc::clone(&choose) as Rc<dyn Fn(Pane)>,
    };
    let last = match &*builds.borrow() {
        (true, _, _) => Last::Running,
        (false, 0, _) => Last::None,
        (false, _, _) => last_build.borrow().clone(),
    };
    let (to, n) = aim.get();
    let aim_at = |pane: Pane, child: Element| {
        let token = if to == pane { n } else { 0 };
        component(
            aimed,
            Aim {
                child: Rc::new(child),
                token,
            },
        )
    };
    let panes = Panes {
        bar: layout::bar(&tilde(&root), branch.as_deref(), &last),
        tree: aim_at(Pane::Files, tree.into()),
        search: aim_at(Pane::Search, search.into()),
        results,
        editor: aim_at(Pane::Editor, editor),
        diff: aim_at(Pane::Diff, diff),
        preview: aim_at(Pane::Preview, preview),
        log: aim_at(Pane::Build, log.borrow().view.clone()),
        terminal: aim_at(Pane::Terminal, terminal.into()),
        keys: layout::keys(bp),
    };

    let build = {
        let (root, sender, toasts) = (Rc::clone(&root), sender, use_toasts(cx));
        move || {
            if builds.borrow().0 {
                toasts.push(Toast::new("A build is running already").source("build"));
                return;
            }
            let Some((program, args)) = build::command(&root) else {
                let why = "Nothing to build here, there's no Cargo.toml or Makefile";
                toasts.push(Toast::new(why).variant(Variant::Warning).source("build"));
                return;
            };
            let Some(pipe) = log.borrow().pipe.as_ref().and_then(|p| p.try_clone().ok()) else {
                return;
            };
            builds.borrow_mut().0 = true;
            fresh.update(|n| *n += 1);
            let (root, sender) = (root.as_ref().clone(), sender.clone());
            thread::spawn(move || build::run(&root, program, args, pipe, &sender));
        }
    };

    layout::screen(&view, panes).on_key(move |key: &KeyEvent| {
        if key.mods != Mods::ALT {
            return Handled::No;
        }
        match key.code {
            KeyCode::Char(c @ '1'..='7') => {
                let at = c.to_digit(10).and_then(|d| usize::try_from(d).ok());
                if let Some(pane) = at.and_then(|d| Pane::ALL.get(d - 1)) {
                    choose(*pane);
                }
            }
            KeyCode::Char('m') => build(),
            KeyCode::Char('r') => fresh.update(|n| *n += 1),
            _ => return Handled::No,
        }
        Handled::Yes
    })
}

/// The search's hits, Enter opens one.
fn results(found: Option<Rc<Found>>, open: &Rc<dyn Fn(PathBuf)>) -> Element {
    let Some(found) = found else {
        return layout::empty("results", "Type in the search line above, Enter searches.");
    };
    let title = match (found.hits.len(), found.cut) {
        (0, _) => format!("nothing for {}", found.query),
        (n, true) => format!("first {n} for {}", found.query),
        (1, false) => format!("1 hit for {}", found.query),
        (n, false) => format!("{n} hits for {}", found.query),
    };
    let items = found.hits.iter().enumerate().map(|(i, hit)| {
        let name = hit
            .path
            .file_name()
            .map_or_else(|| hit.shown.clone(), |n| n.to_string_lossy().into_owned());
        ListItem::new(format!("{name}:{}  {}", hit.line, hit.text)).key(i)
    });
    let open = Rc::clone(open);
    let query = found.query.clone();
    List::new(items)
        .title(title)
        .on_pick(move |key| {
            if let Some(hit) = key.parse::<usize>().ok().and_then(|i| found.hits.get(i)) {
                open(hit.path.clone());
            }
        })
        .key(query)
        .into()
}

/// The diff pane for `picked`, once git's answer for it is in.
fn diff_pane(root: &Path, picked: Option<&Path>, diff: Option<&git::Diff>) -> Element {
    let Some(picked) = picked else {
        return layout::empty("diff", "Pick a file to see what changed in it.");
    };
    let name = git::inside(root, picked).map_or_else(
        || picked.display().to_string(),
        |rel| rel.display().to_string(),
    );
    match diff {
        Some(d) if d.path == picked && !d.text.is_empty() => {
            Diff::unified(d.text.clone()).title(name).into()
        }
        Some(d) if d.path == picked && d.tracked => {
            layout::empty(&name, "No changes since the last commit.")
        }
        Some(d) if d.path == picked => layout::empty(&name, "Git doesn't track this file."),
        _ => layout::empty(&name, "Asking git…"),
    }
}

/// A Markdown file laid out, read through the same bounded read the file
/// viewer uses.
fn preview(picked: Option<&Path>) -> Element {
    let Some(path) = picked else {
        return layout::empty("preview", "Markdown files show here as they'd read.");
    };
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let markdown = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    if !markdown {
        return layout::empty(&name, "Only Markdown files have a preview.");
    }
    match i3tui_content::preview::head(path, i3tui_content::preview::READ) {
        Ok((bytes, _)) => match i3tui_content::preview::text_of(&bytes) {
            Some(text) => Markdown::new(text.into_owned()).title(name).into(),
            None => layout::empty(&name, "It isn't text."),
        },
        Err(why) => layout::empty(&name, &format!("It can't be read: {why}")),
    }
}

/// A pane, and how many times focus was sent to it.
#[derive(Clone)]
struct Aim {
    child: Rc<Element>,
    token: u64,
}

impl PartialEq for Aim {
    fn eq(&self, other: &Self) -> bool {
        self.token == other.token && Rc::ptr_eq(&self.child, &other.child)
    }
}

/// Takes focus each time its token changes to a new number.
fn aimed(cx: &mut Cx, aim: &Aim) -> Element {
    let focus = cx.use_focus();
    let seen = cx.use_ref(|| 0u64);
    if *seen.borrow() != aim.token {
        *seen.borrow_mut() = aim.token;
        if aim.token != 0 {
            focus.request();
        }
    }
    (*aim.child).clone()
}

/// The folder's own name, for the tree's title.
fn folder_name(root: &Path) -> String {
    root.file_name()
        .map_or_else(|| "/".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The folder with your home folder as `~`.
fn tilde(root: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home
        .as_deref()
        .and_then(|home| root.strip_prefix(home).ok())
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => root.display().to_string(),
    }
}

/// Your shell's name, for the terminal's title.
fn shell() -> String {
    std::env::var("SHELL")
        .ok()
        .and_then(|s| s.rsplit('/').next().map(str::to_owned))
        .unwrap_or_else(|| "sh".to_owned())
}
