//! The autocomplete: each way it was asked to work, kept with its test.
//! `make component C=autocomplete` runs these.
#![allow(clippy::unwrap_used, reason = "tests")]

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "autocomplete",
    Autocomplete::new(["apple", "pear"]).label("Fruit")
);

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_components::{Autocomplete, Reply, Suggestion};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{KeyCode, Mods};
use i3tui_theme::{Role, Theme};
use ratatui_core::style::Modifier;
use serde_json::{Value, json};

const FRUIT: [&str; 5] = ["apple", "apricot", "banana", "pear", "plum"];

/// What it said, in order.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl Heard {
    fn on(&self, auto: Autocomplete) -> Autocomplete {
        let (changed, chose, moved) = (self.clone(), self.clone(), self.clone());
        auto.on_change(move |v| changed.0.borrow_mut().push(format!("change {v}")))
            .on_choose(move |v| chose.0.borrow_mut().push(format!("choose {}", v.join(","))))
            .on_select(move |v| moved.0.borrow_mut().push(format!("select {v}")))
    }

    fn said(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    fn last(&self) -> Option<String> {
        self.0.borrow().last().cloned()
    }
}

/// `auto` focused on a 40 × 14 screen.
fn focused(auto: Autocomplete) -> TestApp {
    let mut t = app(auto, 40, 14);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t
}

/// Where `text` starts on the screen, as (column, row).
fn at(t: &TestApp, text: &str) -> Option<(u16, u16)> {
    let buf = t.buffer();
    (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        let at = line.find(text)?;
        let x = i3tui_text::cells::width(&line[..at]).get();
        Some((x, y))
    })
}

/// The rows of the screen below the field, the open list.
fn listed(t: &TestApp) -> String {
    t.screen().lines().skip(4).collect::<Vec<_>>().join("\n")
}

#[test]
fn it_names_its_keys() {
    let names: Vec<&str> = Autocomplete::KEYS.iter().map(|k| k.action).collect();
    assert_eq!(
        names,
        [
            "pick",
            "next",
            "prev",
            "remove-last",
            "left",
            "right",
            "remove",
            "close"
        ]
    );
}

/// Typing filters fuzzily, with the matched letters lit, and Enter picks
/// the best match: it's the value, and the field shows it.
#[test]
fn typing_filters_and_lights_the_matched_letters() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).label("Fruit")));
    t.type_text("pl");
    t.frame();
    let list = listed(&t);
    assert!(list.contains("plum"), "{list}");
    assert!(list.contains("apple"), "{list}");
    assert!(!list.contains("banana"), "{list}");
    let (x, y) = at(&t, "apple").unwrap();
    let theme = Theme::default();
    let p = &t.buffer()[(x + 1, y)];
    assert_eq!(p.fg, theme.colour(Role::Indicator), "p of apple lit");
    assert_ne!(t.buffer()[(x, y)].fg, theme.colour(Role::Indicator));
    assert!(p.modifier.contains(Modifier::BOLD));
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["change plum"]);
    assert!(!t.screen().contains("apple"), "closed: {}", t.screen());
    assert!(t.screen().contains("plum"), "{}", t.screen());
}

/// Down opens the list and moves through it, Enter picks, Esc closes it
/// with nothing changed.
#[test]
fn arrows_move_enter_picks_and_esc_closes() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT)));
    t.press(KeyCode::Down);
    t.frame();
    assert!(listed(&t).contains("banana"), "opened: {}", t.screen());
    t.press(KeyCode::Down);
    t.press(KeyCode::Down);
    t.frame();
    assert_eq!(heard.said(), ["select apricot", "select banana"]);
    t.press(KeyCode::Esc);
    t.frame();
    assert!(!listed(&t).contains("banana"), "closed: {}", t.screen());
    t.press_with(KeyCode::Char('n'), Mods::CTRL);
    t.press(KeyCode::Up);
    t.press(KeyCode::Down);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("change apricot"));
    assert!(t.screen().contains("apricot"), "{}", t.screen());
}

/// Without free solo the value is always an option: what matches
/// nothing says so, and Enter keeps the value it had.
#[test]
fn the_value_must_be_an_option() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).value("pear")));
    assert!(t.screen().contains("pear"), "{}", t.screen());
    t.press(KeyCode::Backspace);
    t.type_text("zz");
    t.frame();
    assert!(t.screen().contains("No options"), "{}", t.screen());
    t.press(KeyCode::Enter);
    t.frame();
    assert!(heard.said().is_empty(), "{:?}", heard.said());
    assert!(
        t.screen().contains("pear"),
        "the value again: {}",
        t.screen()
    );
    assert!(!t.screen().contains("peazz"), "{}", t.screen());
}

/// Free solo, the options are only suggestions: Enter takes what's
/// typed when the arrows aren't on an option.
#[test]
fn free_solo_takes_what_is_typed() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).free_solo(true)));
    t.type_text("ap");
    t.frame();
    assert!(listed(&t).contains("apple"), "suggested: {}", t.screen());
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["change ap"]);
    t.type_text("ricot");
    t.press(KeyCode::Down);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("change apricot"));
    t.type_text("kiwi");
    t.frame();
    assert!(!t.screen().contains("No options"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("change apricotkiwi"));
}

/// Several: each pick is a chip, the list stays open with the picks
/// ticked, and Backspace with nothing typed takes the last chip away.
#[test]
fn multiple_picks_are_chips_and_backspace_takes_the_last() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).multiple(true)));
    t.type_text("ban");
    t.press(KeyCode::Enter);
    t.type_text("pe");
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["choose banana", "choose banana,pear"]);
    let screen = t.screen();
    assert!(screen.contains(" banana   pear "), "{screen}");
    assert!(screen.contains("[x] banana"), "ticked: {screen}");
    t.press(KeyCode::Backspace);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("choose banana"));
    t.type_text("kiwi");
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(
        heard.last().as_deref(),
        Some("choose banana"),
        "kiwi isn't one"
    );
}

/// Several and free solo: what's typed is a chip too.
#[test]
fn multiple_free_solo_makes_a_chip_of_what_is_typed() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).multiple(true).free_solo(true)));
    t.type_text("kiwi");
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["choose kiwi"]);
    assert!(t.screen().contains(" kiwi "), "{}", t.screen());
}

/// A click on an option picks it.
#[test]
fn a_click_picks_an_option() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT)));
    t.press(KeyCode::Down);
    t.frame();
    let (x, y) = at(&t, "banana").unwrap();
    t.click(x, y);
    t.frame();
    assert_eq!(heard.said(), ["change banana"]);
    assert!(!listed(&t).contains("plum"), "closed: {}", t.screen());
}

/// Its value, picked, also goes to `on_event`.
#[test]
fn its_events_go_to_on_event() {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&heard);
    let auto = Autocomplete::new(FRUIT).id("fruit").on_event(move |e| {
        log.borrow_mut()
            .push(format!("{} {} {}", e.id, e.event, e.value));
    });
    let mut t = focused(auto);
    t.type_text("ban");
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(*heard.borrow(), ["fruit change \"banana\""]);
}

/// Options under headings: each group's together under its name, and the
/// arrows pass over the headings.
#[test]
fn options_are_grouped_under_headings() {
    let options = [
        Suggestion::new("apple").group("Fruit"),
        Suggestion::new("leek").group("Vegetables"),
        Suggestion::new("pear").group("Fruit"),
        Suggestion::new("kale").group("Vegetables"),
    ];
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(options)));
    t.press(KeyCode::Down);
    t.frame();
    let rows: Vec<u16> = ["Fruit", "apple", "pear", "Vegetables", "leek", "kale"]
        .iter()
        .map(|s| at(&t, s).unwrap().1)
        .collect();
    assert!(rows.windows(2).all(|w| w[0] < w[1]), "{}", t.screen());
    for _ in 0..2 {
        t.press(KeyCode::Down);
    }
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["select pear", "select leek", "change leek"]);
}

/// Options asked for in code as you type: the list says Loading… until
/// the answer for the last query comes; one for a query typed over is
/// dropped.
#[test]
fn options_loaded_in_code_show_a_loading_row_until_they_come() {
    let asked: Rc<RefCell<Vec<(String, Reply)>>> = Rc::default();
    let keep = Rc::clone(&asked);
    let heard = Heard::default();
    let auto = Autocomplete::new(Vec::<String>::new())
        .load(move |q, reply| keep.borrow_mut().push((q.to_owned(), reply)));
    let mut t = focused(heard.on(auto));
    t.type_text("a");
    t.frame();
    assert!(t.screen().contains("Loading…"), "{}", t.screen());
    t.type_text("l");
    t.frame();
    let queries: Vec<String> = asked.borrow().iter().map(|(q, _)| q.clone()).collect();
    assert_eq!(queries, ["a", "al"]);
    assert!(asked.borrow()[0].1.send(["stale"]));
    t.frame();
    t.frame();
    assert!(
        t.screen().contains("Loading…"),
        "stale dropped: {}",
        t.screen()
    );
    let fresh = asked.borrow()[1].1.clone();
    std::thread::spawn(move || fresh.send(["alpha", "alder"]))
        .join()
        .unwrap();
    assert!(frames_until(&mut t, "alder"), "{}", t.screen());
    assert!(!t.screen().contains("stale"), "{}", t.screen());
    assert!(!t.screen().contains("Loading…"), "{}", t.screen());
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["change alpha"]);
}

/// `.loading(true)` says Loading… in place of the options.
#[test]
fn loading_says_so_in_place_of_the_options() {
    let mut t = focused(Autocomplete::new(FRUIT).loading(true));
    t.press(KeyCode::Down);
    t.frame();
    assert!(t.screen().contains("Loading…"), "{}", t.screen());
    assert!(!t.screen().contains("banana"), "{}", t.screen());
}

/// A host sets the value by id: one option's text, or the chips as a
/// list when it's multiple.
#[test]
fn a_host_sets_the_value_by_id() {
    use i3tui_components::Remote;
    use i3tui_layout::{Col, Row};
    let both: i3tui_kernel::Element = Row::new()
        .child(Col::new(12).child(Autocomplete::new(FRUIT).id("one")))
        .child(Col::new(12).child(Autocomplete::new(FRUIT).multiple(true).id("many")))
        .into();
    let (root, hand) = remote::under(both);
    let mut t = app(root, 40, 14);
    t.frame();
    t.frame();
    let set = Remote::default()
        .set("one", Some(json!("plum")), None, None)
        .set("many", Some(json!(["apple", "pear"])), None, None);
    remote::send(&hand, set);
    t.frame();
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("plum"), "{screen}");
    assert!(screen.contains(" apple   pear "), "{screen}");
}

/// A root whose `Remote` the test changes, the way a linked app's host
/// does.
mod remote {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::Remote;
    use i3tui_kernel::{Cx, Element, Provider, Stream, StreamSender, component};

    type Hand = Rc<RefCell<Option<StreamSender<Remote>>>>;

    #[derive(Clone)]
    struct Props(Rc<Element>, Hand);

    impl PartialEq for Props {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    fn render(cx: &mut Cx, p: &Props) -> Element {
        let (sender, heard) = cx.use_stream::<Remote>(Stream::default());
        let remote = cx.use_state(Remote::default);
        let hand = Rc::clone(&p.1);
        cx.use_effect((), move |()| {
            *hand.borrow_mut() = Some(sender.clone());
        });
        if let Some(last) = heard.into_iter().last() {
            remote.set(last);
        }
        Provider::new(remote.get()).child((*p.0).clone()).into()
    }

    pub(super) fn under(child: impl Into<Element>) -> (Element, Hand) {
        let hand: Hand = Rc::default();
        (
            component(render, Props(Rc::new(child.into()), Rc::clone(&hand))),
            hand,
        )
    }

    pub(super) fn send(hand: &Hand, remote: Remote) {
        if let Some(sender) = hand.borrow().as_ref() {
            let _ = sender.send(remote);
        }
    }
}

/// A source built into the test: it answers each `{"query": …}` with the
/// words that start with it, and keeps the queries in `heard`.
struct Words {
    heard: Arc<Mutex<Vec<String>>>,
}

impl i3tui_runtime::Plugin for Words {
    fn load(&mut self, cx: &i3tui_runtime::PluginCx) -> Result<(), String> {
        let (cx, heard) = (cx.clone(), Arc::clone(&self.heard));
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end {
                let Some(event) = cx.next_event(Duration::from_millis(20)) else {
                    continue;
                };
                let Some(q) = event.get("query").and_then(Value::as_str) else {
                    continue;
                };
                heard.lock().unwrap().push(q.to_owned());
                if q == "slow" {
                    continue;
                }
                let words: Vec<Value> = ["cargo", "carton", "crate"]
                    .iter()
                    .filter(|w| w.starts_with(q))
                    .map(|w| json!({"label": w, "group": "Words"}))
                    .collect();
                cx.emit(&json!({"query": q, "options": words}));
            }
        });
        Ok(())
    }
}

/// Options from a source of the runtime: asked with each query, the
/// loading row until the answer comes, grouped as it says.
#[test]
fn options_from_a_source_are_asked_as_you_type() {
    let rt = i3tui_runtime::Runtime::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    rt.add_source("words", "rust:words").unwrap();
    rt.plugin(
        "words",
        Words {
            heard: Arc::clone(&heard),
        },
    );
    rt.launch();
    let auto = Autocomplete::new(Vec::<String>::new()).source("words");
    let root: i3tui_kernel::Element = i3tui_kernel::Provider::new(rt.clone()).child(auto).into();
    let mut t = app(root, 40, 14);
    t.frame();
    t.press(KeyCode::Tab);
    t.type_text("slow");
    assert!(frames_until(&mut t, "Loading…"), "{}", t.screen());
    for _ in 0..4 {
        t.press(KeyCode::Backspace);
    }
    t.type_text("car");
    assert!(frames_until(&mut t, "carton"), "{}", t.screen());
    let screen = t.screen();
    assert!(screen.contains("Words"), "{screen}");
    assert!(!screen.contains("crate"), "{screen}");
    assert_eq!(
        heard.lock().unwrap().last().map(String::as_str),
        Some("car")
    );
    rt.stop_all();
}

/// The `×` shows while there's something to clear, and a click on it
/// clears the value and what's typed.
#[test]
fn the_cross_clears_it() {
    let heard = Heard::default();
    let mut t = focused(heard.on(Autocomplete::new(FRUIT).value("pear")));
    assert!(t.screen().contains("× ▾"), "{}", t.screen());
    let (x, y) = at(&t, "×").unwrap();
    t.click(x, y);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("change "));
    assert!(!t.screen().contains("pear"), "{}", t.screen());
    assert!(!t.screen().contains('×'), "nothing left to clear");
    // Not clearable: no `×`.
    let t = focused(Autocomplete::new(FRUIT).value("pear").clearable(false));
    assert!(!t.screen().contains('×'), "{}", t.screen());
}

/// Several: the cross clears every chip.
#[test]
fn the_cross_clears_the_chips() {
    let heard = Heard::default();
    let mut t = focused(
        heard.on(Autocomplete::new(FRUIT)
            .multiple(true)
            .values(["pear", "plum"])),
    );
    t.press(KeyCode::Esc);
    t.frame();
    let (x, y) = at(&t, "×").unwrap();
    t.click(x, y);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("choose "));
}

/// Left from the start of the text goes to the chips; Left and Right
/// move along them, Delete removes the one it's on, Esc goes back.
#[test]
fn the_keys_move_along_the_chips() {
    let heard = Heard::default();
    let auto = Autocomplete::new(FRUIT)
        .multiple(true)
        .values(["apple", "pear", "plum"]);
    let mut t = focused(heard.on(auto));
    t.press(KeyCode::Esc);
    t.press(KeyCode::Left);
    t.frame();
    assert!(
        t.screen().contains(" plum x "),
        "on the last: {}",
        t.screen()
    );
    t.press(KeyCode::Left);
    t.frame();
    assert!(t.screen().contains(" pear x "), "{}", t.screen());
    t.press(KeyCode::Delete);
    t.frame();
    assert_eq!(heard.last().as_deref(), Some("choose apple,plum"));
    assert!(
        t.screen().contains(" plum x "),
        "the next moves in: {}",
        t.screen()
    );
    t.press(KeyCode::Right);
    t.press(KeyCode::Right);
    t.frame();
    assert!(
        !t.screen().contains(" x "),
        "back in the text: {}",
        t.screen()
    );
    // Typing on a chip types into the text.
    t.press(KeyCode::Left);
    t.type_text("b");
    t.frame();
    assert!(!t.screen().contains(" plum x "), "{}", t.screen());
    assert!(
        t.screen().contains("banana"),
        "the list for b: {}",
        t.screen()
    );
}

/// Below `Sm` the list goes across the screen, what's typed over it.
#[test]
fn on_a_small_screen_the_list_goes_across() {
    let auto = Autocomplete::new(FRUIT).label("Fruit");
    let mut t = app(auto, 30, 14);
    t.frame();
    t.press(KeyCode::Tab);
    t.type_text("p");
    t.frame();
    let screen = t.screen();
    let rows: Vec<&str> = screen.lines().collect();
    // The panel's edges at the screen's.
    let wide = rows
        .iter()
        .any(|r| r.starts_with("▏ pear") && r.trim_end().ends_with('▕'));
    assert!(wide, "{}", t.screen());
    assert!(
        rows.iter().any(|r| r.starts_with("▏ Fruit")),
        "{}",
        t.screen()
    );
    assert!(
        rows.iter().any(|r| r.starts_with("▏ p ")),
        "what's typed: {}",
        t.screen()
    );
}
