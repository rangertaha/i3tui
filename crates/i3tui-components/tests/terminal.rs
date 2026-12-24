//! The terminal: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=terminal` runs these.
#![cfg(all(target_os = "linux", feature = "terminal"))]

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

use i3tui_components::Terminal;

// A recording: what a program wrote, drawn with no program run.
contract!("terminal", Terminal::output("$ ls\r\nnotes.txt\r\n"));

/// A program slow to start: the bar and its label until it first writes,
/// then the program's own screen and no bar.
#[test]
fn loading_shows_a_bar_until_the_program_first_writes() {
    let slow = Terminal::command("sh", ["-c", "sleep 0.4; echo ready now; sleep 5"])
        .loading("starting orders");
    let mut t = app(slow, 50, 8);
    t.frame();
    assert!(t.screen().contains("starting orders"), "{}", t.screen());
    assert!(bar_drawn(&t), "the bar, its label in it: {}", t.screen());
    assert!(frames_until(&mut t, "ready now"), "{}", t.screen());
    t.frame();
    assert!(!t.screen().contains("starting orders"), "{}", t.screen());
    assert!(!bar_drawn(&t), "{}", t.screen());
}

/// Whether the label's line has cells in a colour of their own: the bar,
/// drawn in colour, the label in it.
fn bar_drawn(t: &i3tui_kernel::testing::TestApp) -> bool {
    let buf = t.buffer();
    let Some(label) = (0..buf.area.height).find(|&y| {
        (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>()
            .contains("starting")
    }) else {
        return false;
    };
    let y = label;
    (1..buf.area.width.saturating_sub(1)).any(|x| {
        let cell = &buf[(x, y)];
        cell.bg != ratatui_core::style::Color::Reset
    })
}

/// Without it, nothing covers the screen while the program starts.
#[test]
fn without_loading_there_is_no_bar() {
    let slow = Terminal::command("sh", ["-c", "sleep 5"]).title("orders");
    let mut t = app(slow, 50, 8);
    t.frame();
    assert!(!t.screen().contains("starting"), "{}", t.screen());
}

/// A program that ends before writing anything ends the bar too, so its
/// exit code shows.
#[test]
fn a_program_that_ends_silently_ends_the_bar() {
    let quiet = Terminal::command("sh", ["-c", "sleep 0.2; exit 3"]).loading("starting");
    let mut t = app(quiet, 50, 8);
    assert!(frames_until(&mut t, "exited 3"), "{}", t.screen());
    assert!(!t.screen().contains("starting"), "{}", t.screen());
}

/// A folder holding a stand-in `sudo` for a test, first on the PATH the
/// Terminal's program gets: like sudo's `-A`, it runs `$SUDO_ASKPASS` for
/// the password unless `REMEMBERED` is set, takes `right`, says
/// `Sorry, try again.` to anything else, and gives up after three tries.
struct FakeSudo(std::path::PathBuf);

impl FakeSudo {
    fn new(test: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let folder =
            std::env::temp_dir().join(format!("i3tui-fake-sudo-{test}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let sudo = folder.join("sudo");
        let script = r#"#!/bin/sh
[ "$1" = "-A" ] && shift
[ "$1" = "--" ] && shift
if [ -z "$REMEMBERED" ]; then
  tries=0
  while :; do
    pass=$("$SUDO_ASKPASS")
    [ "$pass" = right ] && break
    tries=$((tries + 1))
    if [ -z "$pass" ] || [ $tries -ge 3 ]; then echo "sudo: no password"; exit 1; fi
    echo "Sorry, try again."
  done
fi
exec "$@"
"#;
        let _ = std::fs::write(&sudo, script);
        let _ = std::fs::set_permissions(&sudo, std::fs::Permissions::from_mode(0o755));
        Self(folder)
    }

    /// `program` run as root through it.
    fn run(&self, program: &str) -> Terminal {
        let path = format!(
            "{}:{}",
            self.0.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Terminal::command("sh", ["-c", program])
            .env("PATH", &path)
            .as_root(true)
    }
}

impl Drop for FakeSudo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Waits for the password field, and for it to have the focus, as a
/// person sees it before typing: until then, keys reach neither it nor
/// the program.
fn field_up(t: &mut i3tui_kernel::testing::TestApp) {
    assert!(frames_until(t, "sudo password to run sh"), "{}", t.screen());
    t.frame();
    t.frame();
}

/// Sudo asking: the field comes up, what's typed shows as dots, and
/// Enter hands it to sudo, which runs the program.
#[test]
fn as_root_asks_for_sudos_password_in_a_field_and_runs_the_program() {
    let sudo = FakeSudo::new("asks");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.type_text("right");
    t.frame();
    assert!(t.screen().contains("•••••"), "{}", t.screen());
    assert!(!t.screen().contains("right"), "never shown: {}", t.screen());
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
    assert!(!t.screen().contains("sudo password"), "{}", t.screen());
}

/// A wrong password: sudo says so, and the field comes up again.
#[test]
fn a_wrong_password_brings_the_field_back() {
    let sudo = FakeSudo::new("wrong");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.type_text("nope");
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "Sorry, try again."), "{}", t.screen());
    field_up(&mut t);
    t.type_text("right");
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
}

/// Esc gives sudo no password: it gives up, and the program never runs.
#[test]
fn esc_in_the_field_gives_sudo_none() {
    let sudo = FakeSudo::new("esc");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.press(i3tui_kernel::KeyCode::Esc);
    assert!(frames_until(&mut t, "exited 1"), "{}", t.screen());
    assert!(!t.screen().contains("running as root"), "{}", t.screen());
}

/// Sudo that still remembers the password asks nothing: no field.
#[test]
fn no_field_when_sudo_remembers() {
    let sudo = FakeSudo::new("remembered");
    let mut t = app(
        sudo.run("echo running as root; sleep 5")
            .env("REMEMBERED", "1"),
        60,
        10,
    );
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
    assert!(!t.screen().contains("sudo password"), "{}", t.screen());
}

/// A linked program: it's told a socket in `I3TUI_LINK`. This test plays
/// the program, joining there as an i3tui app would: it's sent the app's
/// colours, its title and status show on the border, and its events come
/// out of the Terminal's own `on_event`, their ids after the Terminal's.
#[test]
fn a_linked_program_joins_and_shows_as_the_apps_own() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use i3tui_link::{Address, Event, Hello, Link, Message, PROTOCOL, Role};

    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let told = dir.path().join("link");
    let script = format!(
        "echo \"$I3TUI_LINK\" > '{}'; echo started; sleep 30",
        told.display()
    );
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let term = Terminal::command("sh", ["-c", script.as_str()])
        .id("orders")
        .linked(true)
        .on_event(move |e| log.borrow_mut().push(e.clone()));
    // In a pane that lists what it's told of its keys.
    let notes = i3tui_components::PaneNotes::default();
    let root: i3tui_kernel::Element = i3tui_kernel::Provider::new(notes.clone())
        .child(term)
        .into();
    // Wide enough for the border to show a title.
    let mut t = app(root, 100, 8);
    assert!(frames_until(&mut t, "started"), "{}", t.screen());
    let said = std::fs::read_to_string(&told).unwrap_or_default();
    let Ok(at) = Address::parse(said.trim()) else {
        panic!("told an address: {said:?}")
    };
    let hello = Hello {
        role: Role::Child,
        name: "orders".to_owned(),
        instance: "run-1".to_owned(),
        session: String::new(),
        protocol: PROTOCOL,
        can: Vec::new(),
    };
    let Ok((mut child, host)) = Link::join(&at, &hello) else {
        panic!("joins")
    };
    assert_eq!(host.role, Role::Host);
    let Ok(Some(Message::Config(config))) = child.reader.recv() else {
        panic!("sent its settings first")
    };
    assert!(config.theme.contains_key("danger"), "{:?}", config.theme);

    for message in [
        Message::Title {
            text: "Orders desk".to_owned(),
        },
        Message::Status {
            text: "3 open".to_owned(),
        },
        Message::Keys {
            keys: vec![i3tui_link::Key {
                keys: "g o".to_owned(),
                does: "go to the order".to_owned(),
            }],
        },
        Message::Event {
            event: Event {
                id: "tickets/Button#send".to_owned(),
                event: "press".to_owned(),
                value: serde_json::json!("Send"),
            },
        },
    ] {
        assert!(child.writer.send(&message).is_ok());
    }
    let start = Instant::now();
    while (heard.borrow().is_empty() || !t.screen().contains("3 open"))
        && start.elapsed() < Duration::from_secs(5)
    {
        t.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    let screen = t.screen();
    assert!(screen.contains("Orders desk"), "{screen}");
    assert!(screen.contains("3 open"), "{screen}");
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].id, "orders/tickets/Button#send");
    assert_eq!(
        notes.keys(),
        [("g o".to_owned(), "go to the order".to_owned())]
    );
    assert_eq!(heard[0].event, "press");
}

/// What the app sets in a linked program goes to it as `set` messages,
/// each as it's set.
#[test]
fn what_the_app_sets_goes_to_the_linked_program() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::Remote;
    use i3tui_kernel::{Cx, Element, Stream, StreamSender, component};
    use i3tui_link::{Address, Hello, Link, Message, PROTOCOL, Role};

    type Hand = Rc<RefCell<Option<StreamSender<Remote>>>>;
    #[derive(Clone)]
    struct Props(String, Hand);
    impl PartialEq for Props {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    fn render(cx: &mut Cx, p: &Props) -> Element {
        let (sender, heard) = cx.use_stream::<Remote>(Stream::default());
        let sets = cx.use_state(Remote::default);
        let hand = Rc::clone(&p.1);
        cx.use_effect((), move |()| {
            *hand.borrow_mut() = Some(sender.clone());
        });
        if let Some(last) = heard.into_iter().last() {
            sets.set(last);
        }
        Terminal::command("sh", ["-c", p.0.as_str()])
            .linked(true)
            .sets(sets.get())
            .into()
    }

    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let told = dir.path().join("link");
    let script = format!(
        "echo \"$I3TUI_LINK\" > '{}'; echo started; sleep 30",
        told.display()
    );
    let hand: Hand = Rc::default();
    let mut t = app(component(render, Props(script, Rc::clone(&hand))), 60, 8);
    assert!(frames_until(&mut t, "started"), "{}", t.screen());
    let said = std::fs::read_to_string(&told).unwrap_or_default();
    let Ok(at) = Address::parse(said.trim()) else {
        panic!("told an address: {said:?}")
    };
    let hello = Hello {
        role: Role::Child,
        name: "orders".to_owned(),
        instance: "run-1".to_owned(),
        session: String::new(),
        protocol: PROTOCOL,
        can: Vec::new(),
    };
    let Ok((mut child, _)) = Link::join(&at, &hello) else {
        panic!("joins")
    };
    assert!(matches!(child.reader.recv(), Ok(Some(Message::Config(_)))));
    let sets = Remote::default().set("qty", Some(serde_json::json!(2500)), Some(true), None);
    if let Some(sender) = hand.borrow().as_ref() {
        let _ = sender.send(sets);
    }
    t.frame();
    t.frame();
    let got = loop {
        match child.reader.recv() {
            Ok(Some(Message::Set {
                id, value, focus, ..
            })) => break (id, value, focus),
            Ok(Some(_)) => {}
            other => panic!("no set came: {other:?}"),
        }
    };
    assert_eq!(
        got,
        ("qty".to_owned(), Some(serde_json::json!(2500)), Some(true))
    );
}

/// A program asking its terminal's colours (OSC 11 the ground, OSC 4 a
/// named one) is told the theme's, so it draws in them.
#[test]
fn a_program_asking_its_colours_is_told_the_themes() {
    // Reads the answers raw, and prints them with ESC and \ as E and B.
    let script = r#"stty -icanon -echo min 0 time 20
printf '\033]11;?\033\\'; a=$(dd bs=64 count=1 2>/dev/null)
printf '\033]4;1;?\033\\'; b=$(dd bs=64 count=1 2>/dev/null)
printf 'heard %s %s\n' "$a" "$b" | tr '\033\\' 'EB'
sleep 5"#;
    let mut t = app(Terminal::command("sh", ["-c", script]), 100, 8);
    assert!(frames_until(&mut t, "heard"), "{}", t.screen());
    let theme = i3tui_theme::Theme::default();
    let hex = |role| match theme.colour(role) {
        ratatui_core::style::Color::Rgb(r, g, b) => {
            format!("rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}")
        }
        other => panic!("{other:?}"),
    };
    let screen = t.screen();
    assert!(
        screen.contains(&format!("E]11;{}EB", hex(i3tui_theme::Role::Ground))),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("E]4;1;{}EB", hex(i3tui_theme::Role::Danger))),
        "{screen}"
    );
}

/// vt100 without `std`: vte keeps at most 1024 bytes of an OSC string, so
/// a title never ended can't grow without end.
#[test]
fn a_title_however_long_is_held_to_a_bound() {
    struct Longest(usize);
    impl vt100::Callbacks for Longest {
        fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
            self.0 = self.0.max(title.len());
        }
    }
    let size = |n: u16| std::num::NonZeroU16::new(n).unwrap_or(std::num::NonZeroU16::MIN);
    let mut parser = vt100::Parser::new_with_callbacks(size(2), size(4), 0, Longest(0));
    parser.process(b"\x1b]2;");
    parser.process("A".repeat(1 << 20).as_bytes());
    parser.process(b"\x07");
    let longest = parser.callbacks().0;
    assert!(longest > 0 && longest <= 1024, "{longest}");
}

/// `h j k l` and the arrows typed to the program moved the focus on to
/// what's beside the terminal.
#[test]
fn what_is_typed_to_the_program_never_leaves_the_terminal() {
    use i3tui_kernel::{Element, KeyCode, Text};
    let side = Element::from(Text::new("beside"))
        .focusable(true)
        .key("beside");
    let shell = Element::from(Terminal::command("cat", Vec::<String>::new())).key("shell");
    let root = i3tui_layout::Row::new().child(shell).child(side);
    let mut t = app(root, 60, 8);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.focused().unwrap_or_default().contains("shell"));
    t.type_text("hjkl");
    for way in [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down] {
        t.press(way);
        t.frame();
    }
    assert!(t.focused().unwrap_or_default().contains("shell"));
    assert!(frames_until(&mut t, "hjkl"), "{}", t.screen());
}

/// An editor run in the terminal keeps them too: it's moved round in with
/// `h j k l`.
#[test]
fn an_editor_s_program_keeps_every_move() {
    use i3tui_components::Editor;
    use i3tui_kernel::{Element, KeyCode, Text};
    let file = tempfile::NamedTempFile::new().unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(file.path(), "the summary\n").unwrap_or_else(|e| panic!("{e}"));
    let side = Element::from(Text::new("beside"))
        .focusable(true)
        .key("beside");
    let editor = Editor::program("tail", file.path()).args(["-f"]);
    let root = i3tui_layout::Row::new()
        .child(Element::from(editor).key("editor"))
        .child(side);
    let mut t = app(root, 60, 8);
    assert!(frames_until(&mut t, "the summary"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for way in [
        KeyCode::Char('h'),
        KeyCode::Char('j'),
        KeyCode::Char('k'),
        KeyCode::Char('l'),
        KeyCode::Left,
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::Right,
    ] {
        t.press(way);
        t.frame();
        let on = t.focused().unwrap_or_default();
        assert!(on.contains("editor"), "{way:?} went to {on}");
    }
}

/// The next program had the last one's exit and screen, and its end,
/// heard late, was taken for the new one's.
#[test]
fn another_program_starts_with_nothing_of_the_last_one_s() {
    use i3tui_kernel::{Cx, Element, Stream, StreamSender, component};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone)]
    struct Next(Rc<RefCell<Option<StreamSender<()>>>>);
    impl PartialEq for Next {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }
    fn two(cx: &mut Cx, next: &Next) -> Element {
        let (sender, heard) = cx.use_stream::<()>(Stream::default());
        let second = cx.use_state(|| false);
        *next.0.borrow_mut() = Some(sender);
        if !heard.is_empty() {
            second.set(true);
        }
        let line = if second.get() {
            "echo second one; sleep 5"
        } else {
            "echo first one; exit 3"
        };
        Terminal::command("sh", ["-c", line]).into()
    }
    let next = Next(Rc::default());
    let mut t = app(component(two, next.clone()), 60, 10);
    assert!(frames_until(&mut t, "exited 3"), "{}", t.screen());
    if let Some(next) = next.0.borrow().as_ref() {
        assert!(next.send(()).is_ok());
    }
    assert!(frames_until(&mut t, "second one"), "{}", t.screen());
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        t.frame();
    }
    let screen = t.screen();
    assert!(!screen.contains("first one"), "{screen}");
    assert!(!screen.contains("exited"), "{screen}");
}

/// A program that isn't reading held up the whole app for a big paste.
#[test]
fn a_paste_to_a_program_not_reading_holds_nothing_up() {
    use i3tui_kernel::{Event, KeyCode};
    let deaf = Terminal::command("sh", ["-c", "stty raw; echo up; exec sleep 30"]);
    let mut t = app(deaf, 60, 10);
    assert!(frames_until(&mut t, "up"), "{}", t.screen());
    t.press(KeyCode::Tab);
    let view = t.view();
    let start = std::time::Instant::now();
    t.with(|k| k.event(view, Event::Paste("x".repeat(500_000))));
    t.frame();
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
}

/// Scrolled back, the lines slid up as more came in.
#[test]
fn lines_scrolled_back_to_stay_as_more_come_in() {
    use i3tui_kernel::testing::Step;
    let print = Terminal::command("sh", ["-c", "seq 100 160; sleep 1; seq 200 230; sleep 5"]);
    let mut t = app(print, 30, 8);
    assert!(frames_until(&mut t, "160"), "{}", t.screen());
    for _ in 0..4 {
        t.apply(Step::Wheel {
            x: 5,
            y: 3,
            down: false,
        });
    }
    t.frame();
    let before = t.screen();
    assert!(!before.contains("160"), "{before}");
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_millis(1600) {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let rows = |s: &str| {
        s.lines()
            .filter(|l| l.contains("14"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&t.screen()), rows(&before), "{}", t.screen());
}
