//! The Coding app's picture: the app's own layout from `examples/coding`
//! with a made-up project in it. Nothing runs: the editor holds a fixed
//! buffer, the diff, the build log and the terminal fixed text, and the
//! tree is made up, not read from disk.

#[path = "../coding/files.rs"]
mod files;
#[path = "../coding/layout.rs"]
mod layout;

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i3tui_components::{
    Diff, Editor, Input, InputKind, Layers, List, ListItem, LogView, Look, Notifications, Terminal,
    Toasts, Tree,
};
use i3tui_kernel::{Element, Event, Kernel, KeyCode, KeyEvent, Mods, Provider, Viewport};
use i3tui_layout::Breakpoint;
use i3tui_theme::{Role, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::components::Picture;
use files::{Changes, Node};
use layout::{Last, Pane, Panes, View};

const WIDTH: u16 = 160;
const HEIGHT: u16 = 45;

/// Where the made-up project sits.
const ROOT: &str = "/home/you/projects/orbit";

/// The file open in the editor.
const APP_RS: &str = "use std::path::PathBuf;

use crate::config::Config;

/// What the command line asked for.
#[derive(Debug, Default)]
pub struct Args {
    pub config: Option<PathBuf>,
    pub verbose: bool,
    pub files: Vec<PathBuf>,
}

/// Reads the arguments, past the program's name.
pub fn parse_args(mut args: impl Iterator<Item = String>) -> Args {
    let mut out = Args::default();
    args.next();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            \"-c\" | \"--config\" => out.config = args.next().map(PathBuf::from),
            \"-v\" | \"--verbose\" => out.verbose = true,
            _ => out.files.push(PathBuf::from(arg)),
        }
    }
    out
}

pub fn run(args: Args) -> anyhow::Result<()> {
    let config = Config::load(args.config.as_deref())?;
    for file in &args.files {
        config.check(file)?;
    }
    Ok(())
}
";

/// What changed in it since the last commit.
const APP_DIFF: &str = "diff --git a/src/app.rs b/src/app.rs
index 3f2a9c1..8d04b7e 100644
--- a/src/app.rs
+++ b/src/app.rs
@@ -12,13 +12,14 @@ pub struct Args {
 /// Reads the arguments, past the program's name.
 pub fn parse_args(mut args: impl Iterator<Item = String>) -> Args {
     let mut out = Args::default();
     args.next();
     while let Some(arg) = args.next() {
         match arg.as_str() {
-            \"-c\" => out.config = args.next().map(PathBuf::from),
+            \"-c\" | \"--config\" => out.config = args.next().map(PathBuf::from),
+            \"-v\" | \"--verbose\" => out.verbose = true,
             _ => out.files.push(PathBuf::from(arg)),
         }
     }
     out
 }
";

/// The last build, as the log has it.
const BUILD: [&str; 9] = [
    "14:02:07 INFO $ cargo build",
    "14:02:07    Compiling orbit v0.3.0 (/home/you/projects/orbit)",
    "14:02:09 warning: unused variable: `name`",
    "14:02:09   --> src/config.rs:41:9",
    "14:02:09 warning: `orbit` (bin \"orbit\") generated 1 warning",
    "14:02:10     Finished `dev` profile [unoptimized] target(s) in 3.18s",
    "14:02:10 INFO finished in 3.2s",
    "14:03:31 INFO $ cargo build",
    "14:03:32     Finished `dev` profile [unoptimized] target(s) in 0.21s",
];

/// The shell at the bottom, after the tests.
const SHELL: &str = "\x1b[36m~/projects/orbit\x1b[0m \x1b[35mmain*\x1b[0m $ cargo test -q\r\n\
\r\n\
running 14 tests\r\n\
..............\r\n\
test result: \x1b[32mok\x1b[0m. 14 passed; 0 failed; 0 ignored; finished in 0.38s\r\n\
\r\n\
running 3 tests\r\n\
...\r\n\
test result: \x1b[32mok\x1b[0m. 3 passed; 0 failed; 0 ignored; finished in 0.05s\r\n\
\r\n\
\x1b[36m~/projects/orbit\x1b[0m \x1b[35mmain*\x1b[0m $ git add -p src/app.rs";

/// The search, and what it found.
const QUERY: &str = "parse_args";
const HITS: [&str; 5] = [
    "app.rs:14  pub fn parse_args(mut args: impl Iterator<Item = String>) -> Args {",
    "main.rs:9  let args = app::parse_args(std::env::args());",
    "cli.rs:6  let args = parse_args(words(\"orbit -v a.toml\"));",
    "cli.rs:15  let args = parse_args(words(\"orbit --config x.toml\"));",
    "README.md:31  `parse_args` reads the flags before the files.",
];

/// The pictures this file draws.
pub fn pictures() -> Vec<Picture> {
    vec![Picture {
        name: "app-coding",
        title: "Coding: files, an editor on a Rust file, its diff, the build log and a shell",
        buffer: draw(),
    }]
}

/// The made-up project.
fn project() -> (Node, Changes) {
    let root = Path::new(ROOT);
    let src = root.join("src");
    let ui = src.join("ui");
    let tests = root.join("tests");
    let tree = folder(
        root,
        vec![
            folder(
                &src,
                vec![
                    folder(&ui, vec![file(&ui, "mod.rs"), file(&ui, "list.rs")]),
                    file(&src, "app.rs"),
                    file(&src, "config.rs"),
                    file(&src, "main.rs"),
                ],
            ),
            folder(&tests, vec![file(&tests, "cli.rs")]),
            file(root, "Cargo.lock"),
            file(root, "Cargo.toml"),
            file(root, "README.md"),
        ],
    );
    let changed = HashMap::from([
        (src.join("app.rs"), 'M'),
        (ui.join("list.rs"), '?'),
        (root.join("README.md"), 'M'),
    ]);
    (tree, Changes::new(changed))
}

fn folder(path: &Path, kids: Vec<Node>) -> Node {
    Node {
        path: path.to_path_buf(),
        name: name_of(path),
        dir: true,
        kids: Some(Rc::new(kids)),
    }
}

fn file(parent: &Path, name: &str) -> Node {
    Node {
        path: parent.join(name),
        name: name.to_owned(),
        dir: false,
        kids: None,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The open file, written once to a folder of its own so the editor's
/// bar names it.
fn app_rs() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("i3tui-docshots-coding/src");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("app.rs");
    let _ = std::fs::write(&path, APP_RS);
    path
}

/// The screen as the app lays it out at `lg`.
fn screen() -> Element {
    let (root, changes) = project();
    let changes = Rc::new(changes);
    let (notes, colours) = (Rc::clone(&changes), changes);
    let tree = Tree::new(root)
        .children(Node::children)
        .label(|node| node.name.clone())
        .branch(|node| node.dir)
        .note(move |node| notes.note(node))
        .node_variant(move |node| colours.variant(node))
        .title("orbit");
    let results = List::new(
        HITS.iter()
            .enumerate()
            .map(|(i, hit)| ListItem::new(*hit).key(i)),
    )
    .title(format!("{} hits for {QUERY}", HITS.len()));
    let view = View {
        bp: Breakpoint::Lg,
        shown: Pane::Files,
        main: Pane::Editor,
        page: Pane::Editor,
        on_tab: Rc::new(|_| {}),
    };
    let panes = Panes {
        bar: layout::bar("~/projects/orbit", Some("main"), &Last::Passed(0.2)),
        tree: tree.into(),
        search: Input::new(QUERY).kind(InputKind::Search).into(),
        results: results.into(),
        editor: Editor::builtin(app_rs()).into(),
        diff: Diff::unified(APP_DIFF).title("src/app.rs").into(),
        preview: layout::empty("preview", "Only Markdown files have a preview."),
        log: LogView::new(BUILD).title("build").into(),
        terminal: Terminal::output(SHELL).title("zsh").into(),
        keys: layout::keys(Breakpoint::Lg),
    };
    layout::screen(&view, panes)
}

/// Draws the screen with the clock stood still, the tree focused and its
/// cursor on the file that's open.
fn draw() -> Buffer {
    let theme = Theme::default();
    let mut kernel = Kernel::new();
    kernel.set_clock(Arc::new(|| Duration::ZERO));
    let look = Look {
        plain: false,
        still: true,
    };
    let page = Notifications::new().around(Layers::new(Toasts::new(screen())));
    let root = Provider::new(theme.clone()).child(Provider::new(look).child(page));
    let view = kernel.add_view(
        root.into(),
        Viewport {
            width: WIDTH,
            height: HEIGHT,
        },
    );
    let area = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut buffer = Buffer::empty(area);
    kernel.frame(view, &mut buffer);
    for key in [
        KeyCode::Tab,
        KeyCode::Char('l'),
        KeyCode::Char('j'),
        KeyCode::Char('j'),
    ] {
        kernel.event(view, Event::Key(KeyEvent::new(key, Mods::NONE)));
        kernel.frame(view, &mut buffer);
    }
    let mut buffer = Buffer::empty(area);
    kernel.frame(view, &mut buffer);
    let ground = match theme.colour(Role::Ground) {
        Color::Reset => Color::Rgb(0x0b, 0x0f, 0x14),
        colour => colour,
    };
    let text = theme.colour(Role::Text);
    for cell in &mut buffer.content {
        if cell.bg == Color::Reset {
            cell.bg = ground;
        }
        if cell.fg == Color::Reset {
            cell.fg = text;
        }
    }
    buffer
}
