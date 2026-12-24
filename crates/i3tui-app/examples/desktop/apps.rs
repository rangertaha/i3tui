//! What runs in the desktop's panes, each a kernel component. Live, the
//! terminal runs your `$SHELL`, the editor your `$EDITOR`, and the log and
//! the notices come in from threads. Fixed, for the picture, nothing runs
//! and every line is the same each time.

use std::io::{Cursor, Write as _};
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Datelike as _, NaiveDate, NaiveDateTime};
use i3tui_components::calendar::Event as Meeting;
use i3tui_components::{
    Border, Button, Calendar, Card, Editor, FileBrowser, Layers, LogView, Notifications, Terminal,
    Timer, Toasts, use_notifications,
};
use i3tui_kernel::{Cx, Element, Text, component};
use serde_json::json;

/// Live: real programs and feeds. Fixed: the picture's content.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    Live,
    Fixed,
}

/// The folder the desktop keeps its files in: a project for the file
/// browser, and the notes the editor opens.
pub(crate) fn home(content: Content) -> PathBuf {
    let temp = std::env::temp_dir();
    match content {
        Content::Live => temp.join("i3tui-desktop"),
        // Beside the other pictures' samples, cleared with them.
        Content::Fixed => temp.join(format!(
            "i3tui-docshots-samples-{}/desktop",
            std::process::id()
        )),
    }
}

/// A small project, the same names and sizes each time.
fn project(content: Content) -> PathBuf {
    let root = home(content).join("projects/website");
    if content == Content::Fixed {
        let _ = std::fs::remove_dir_all(&root);
    }
    for dir in ["src/pages", "src/styles", "public/img", "scripts"] {
        let _ = std::fs::create_dir_all(root.join(dir));
    }
    let files: [(&str, &str); 9] = [
        ("README.md", README),
        (
            "package.json",
            "{\n  \"name\": \"website\",\n  \"version\": \"1.4.2\"\n}\n",
        ),
        ("deploy.sh", "#!/bin/sh\nrsync -az public/ web1:/srv/www/\n"),
        (
            "CHANGELOG.md",
            "# Changes\n\n## 1.4.2\n\n- Faster image loads\n",
        ),
        (
            "src/main.ts",
            "import { start } from './app';\n\nstart();\n",
        ),
        ("src/app.ts", "export function start() {}\n"),
        ("src/pages/index.html", "<h1>Hello</h1>\n"),
        ("src/styles/site.css", "body { margin: 0; }\n"),
        (".gitignore", "node_modules\ndist\n"),
    ];
    for (name, text) in files {
        let path = root.join(name);
        if content == Content::Fixed || !path.exists() {
            let _ = std::fs::write(path, text);
        }
    }
    root
}

const README: &str = "# website\n\nThe site, built with `npm run build` and sent out with `./deploy.sh`.\n\n- `src/` the pages and styles\n- `public/` what's served\n- `scripts/` the build's helpers\n";

pub(crate) fn files(content: Content) -> Element {
    let root = project(content);
    FileBrowser::new(&root)
        .home(home(content))
        .border(Border::None)
        .into()
}

/// A shell's screen as bytes, nothing run: a build, the tests and git.
const SHELL: &str = "\x1b[36m~/projects/website\x1b[0m \x1b[35mmain\x1b[0m $ npm run build\r\n\
\r\n\
> website@1.4.2 build\r\n\
> vite build\r\n\
\r\n\
\x1b[32mv\x1b[0m 42 modules transformed.\r\n\
dist/index.html        \x1b[2m 0.46 kB\x1b[0m\r\n\
dist/assets/site.css   \x1b[2m 3.18 kB\x1b[0m\r\n\
dist/assets/main.js    \x1b[2m48.02 kB\x1b[0m\r\n\
\x1b[32mbuilt in 812ms\x1b[0m\r\n\
\x1b[36m~/projects/website\x1b[0m \x1b[35mmain\x1b[0m $ git status -s\r\n\
\x1b[31m M\x1b[0m src/app.ts\r\n\
\x1b[31m M\x1b[0m src/styles/site.css\r\n\
\x1b[32m??\x1b[0m src/pages/about.html\r\n\
\x1b[36m~/projects/website\x1b[0m \x1b[35mmain\x1b[0m $ ";

pub(crate) fn terminal(content: Content) -> Element {
    match content {
        Content::Live => Terminal::new()
            .cwd(project(content))
            .border(Border::None)
            .into(),
        Content::Fixed => Terminal::output(SHELL).border(Border::None).into(),
    }
}

const APP_TS: &str = "import { fetchPosts } from './api';
import { render } from './render';

/// How long a post list stays fresh, in seconds.
const FRESH = 60;

let cached: Post[] = [];
let at = 0;

export async function start() {
  const now = Date.now() / 1000;
  if (now - at > FRESH) {
    cached = await fetchPosts();
    at = now;
  }
  render(document.body, cached);
}

export function stale() {
  at = 0;
}
";

pub(crate) fn editor(content: Content) -> Element {
    let path = project(content).join("src/app.ts");
    if content == Content::Fixed || std::fs::metadata(&path).is_ok_and(|m| m.len() < 40) {
        let _ = std::fs::write(&path, APP_TS);
    }
    match content {
        Content::Live => Editor::from_env(&path).border(Border::None).into(),
        Content::Fixed => Editor::builtin(&path).border(Border::None).into(),
    }
}

const NOTES: &str = "# This week

- [x] Ship 1.4.2 to staging
- [ ] Approve the rollout
- [ ] Clear /var on web1
- [ ] Planning on Thursday, bring the roadmap

## Ideas

- A dark theme for the docs
- Cache the post list for a minute
";

/// The notes, in the built-in editor whatever `$EDITOR` is.
pub(crate) fn notes(content: Content) -> Element {
    let path = home(content).join("notes.md");
    if content == Content::Fixed || !path.exists() {
        let _ = std::fs::write(&path, NOTES);
    }
    Editor::builtin(path).border(Border::None).into()
}

/// The service log's lines, as the fixed picture shows them and the live
/// feed cycles through.
const LOG: [&str; 16] = [
    "12:01:04 INFO  server listening on :8080",
    "12:01:09 WARN  slow query 812 ms",
    "12:01:11 ERROR connect db.local:5432 refused",
    "12:01:12 INFO  retrying in 2 s",
    "12:01:14 DEBUG pool size 4",
    "12:01:15 INFO  connected to db.local:5432",
    "12:01:37 INFO  GET /health 200 3 ms",
    "12:01:44 WARN  cache miss ratio 0.41",
    "12:01:48 INFO  GET /posts 200 41 ms",
    "12:01:54 ERROR timeout reading /posts after 5000 ms",
    "12:01:57 INFO  GET /posts 504 5001 ms",
    "12:02:03 INFO  GET /about 200 12 ms",
    "12:02:10 DEBUG cache warmed 128 keys",
    "12:02:16 INFO  GET /posts 200 38 ms",
    "12:02:21 WARN  worker 3 restarted",
    "12:02:30 INFO  GET /health 200 2 ms",
];

pub(crate) fn logs(content: Content) -> Element {
    let view = match content {
        Content::Fixed => LogView::new(LOG),
        Content::Live => {
            let Ok((reader, mut writer)) = std::io::pipe() else {
                return LogView::new(LOG).title("api").into();
            };
            std::thread::spawn(move || {
                for line in LOG.iter().cycle() {
                    let now = chrono::Local::now().format("%H:%M:%S");
                    let rest = line.get(9..).unwrap_or(line);
                    if writeln!(writer, "{now} {rest}").is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(1500));
                }
            });
            LogView::reader(reader)
        }
    };
    view.title("api").border(Border::None).into()
}

/// The notices, each a level, a source, a text and minutes past 9:00.
const NOTICES: [(&str, &str, &str, i64); 7] = [
    ("done", "build", "Pushed main to origin", 60),
    ("warn", "build", "Tests took 4m, the usual is 2m", 152),
    ("error", "build", "Build failed on main", 184),
    ("done", "deploy", "Deployed 1.4.2 to staging", 101),
    ("info", "deploy", "Rollout waits for approval", 178),
    ("warn", "disk", "/var is 94% full on web1", 15),
    ("info", "calendar", "Planning in 15 minutes", 170),
];

/// The notification centre over a small page. It opens with `$mod+n`,
/// which the pane sends once it's drawn, or with the page's button.
pub(crate) fn inbox(content: Content) -> Element {
    let page = component(page, ());
    let centre = match content {
        Content::Fixed => {
            // 18 Dec 2026, a day that's gone, so each row says its day.
            let nine = 1_797_584_400_i64;
            let mut lines = Vec::new();
            for (level, source, text, mins) in NOTICES {
                let at = nine + mins * 60;
                let line =
                    json!({"notify": {"level": level, "source": source, "text": text, "at": at}});
                let _ = writeln!(lines, "{line}");
            }
            Notifications::new().json_lines(Cursor::new(lines))
        }
        Content::Live => {
            let Ok((reader, mut writer)) = std::io::pipe() else {
                return page;
            };
            std::thread::spawn(move || {
                for (level, source, text, _) in NOTICES.iter().cycle() {
                    let line = json!({"notify": {"level": level, "source": source, "text": text}});
                    if writeln!(writer, "{line}").is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(20));
                }
            });
            Notifications::new().json_lines(reader)
        }
    };
    centre.around(Layers::new(Toasts::new(page)))
}

/// What's under the centre: a line and a button that opens it. The
/// button takes the focus, which the centre's `$mod+n` needs.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn page(cx: &mut Cx, _: &()) -> Element {
    let centre = use_notifications(cx);
    Card::new()
        .title("inbox")
        .border(Border::None)
        .child(Text::new("Alt+n opens and closes the centre"))
        .footer(Button::new("Notifications").on_press(move || centre.toggle()))
        .into()
}

/// A day of December 2026, the month the picture shows.
fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap_or_default()
}

fn on(date: NaiveDate, h: u32, m: u32) -> NaiveDateTime {
    date.and_hms_opt(h, m, 0).unwrap_or_default()
}

pub(crate) fn calendar(content: Content) -> Element {
    // Live, the events sit around today, the picture keeps its month.
    let today = match content {
        Content::Live => i3tui_components::today(),
        Content::Fixed => day(18),
    };
    let monday = today - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let at = |days: i64| monday + chrono::Duration::days(days);
    let meet = |id: &str, title: &str, date: NaiveDate, h: u32, m: u32, mins: i64| {
        let start = on(date, h, m);
        Meeting::new(id, title, "meeting").at(start, start + chrono::Duration::minutes(mins))
    };
    let events = vec![
        meet("s1", "Standup", at(0), 9, 30, 15),
        meet("s2", "Standup", at(1), 9, 30, 15),
        Meeting::new("r", "1.4.2 to staging", "release").at(on(at(2), 14, 0), on(at(2), 15, 0)),
        meet("pl", "Planning", at(3), 10, 0, 90),
        Meeting::new("f", "Focus", "focus").at(on(at(3), 13, 0), on(at(3), 16, 0)),
        meet("s5", "Standup", at(4), 9, 30, 15),
        meet("rv", "Review", at(4), 11, 0, 60),
        Meeting::new("inv", "Invoices", "deadline").all_day(at(7)),
        meet("s8", "Standup", at(8), 9, 30, 15),
        Meeting::new("ship", "Ship 1.5.0", "release").at(on(at(9), 14, 0), on(at(9), 16, 0)),
        Meeting::new("hol", "Holiday", "other").all_day(at(11)),
        meet("rt", "Retro", at(-3), 16, 0, 60),
        Meeting::new("dl", "Report due", "deadline").all_day(at(-6)),
    ];
    Calendar::month()
        .title("calendar")
        .date(today)
        .today(today)
        .events(events)
        .border(Border::None)
        .into()
}

pub(crate) fn timer() -> Element {
    Timer::down(Duration::from_mins(25))
        .caption("focus")
        .marks([Duration::from_mins(5)])
        .border(Border::None)
        .into()
}

pub(crate) fn stopwatch() -> Element {
    Timer::up()
        .caption("since you sat down")
        .border(Border::None)
        .into()
}
