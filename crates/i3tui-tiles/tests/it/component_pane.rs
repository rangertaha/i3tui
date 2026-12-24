//! A tree of kernel components in a pane ([`ComponentPane`]): it's handed
//! keys but tiling's `$mod` keys, the mouse from its own top-left, the
//! pane's focus, its size, the theme, its timers' wake-ups, and its
//! cursor goes on the screen.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use i3tui_components::Input;
use i3tui_kernel::{Cx, Element, Handled, Text, component};
use i3tui_theme::{Role, use_theme};
use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Component, ComponentPane, Components, Manager, Theme};
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::support::{press, screen, terminal, type_in};

type Make = Box<dyn Fn() -> ComponentPane>;

/// Opens every pane as the pane `make` makes.
struct Hosting(Make);

impl Components for Hosting {
    fn names(&self) -> Vec<String> {
        vec!["hosted".to_owned()]
    }

    fn default_name(&self) -> String {
        "hosted".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Hosted".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new((self.0)()))
    }
}

/// A manager with one pane of what `make` makes, focused.
fn hosting(make: impl Fn() -> ComponentPane + 'static) -> Manager {
    let config = crate::support::parse_i3("").unwrap_or_else(|err| panic!("{err}"));
    let mut m = Manager::new(config, Box::new(Hosting(Box::new(make))));
    press(&mut m, "Return");
    m
}

/// The inside of the one pane shown on a screen of 60 by 12.
fn inside(m: &Manager) -> Rect {
    m.shown(Rect::new(0, 0, 60, 12))
        .first()
        .map_or_else(|| panic!("a pane is shown"), |(_, area)| *area)
}

#[test]
fn keys_reach_a_hosted_input_and_mod_keys_stay_with_tiling() {
    let typed = Rc::new(RefCell::new(String::new()));
    let seen = Rc::clone(&typed);
    let mut m = hosting(move || {
        let seen = Rc::clone(&seen);
        ComponentPane::new(
            "form",
            Input::new("").on_change(move |text| *seen.borrow_mut() = text),
        )
        .focus_first()
    });
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    type_in(&mut m, "Hi there");
    assert_eq!(*typed.borrow(), "Hi there");
    assert!(screen(&mut m, 60, 12).contains("Hi there"));
    // A second pane, then $mod+h: tiling moves the focus, nothing typed.
    press(&mut m, "$mod+Return");
    let right = m.tree().focused();
    press(&mut m, "$mod+h");
    assert_ne!(m.tree().focused(), right, "tiling took $mod+h");
    assert_eq!(*typed.borrow(), "Hi there");
}

#[test]
fn the_mouse_comes_from_the_pane_s_own_top_left() {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&clicks);
    let mut m = hosting(move || {
        let seen = Rc::clone(&seen);
        let target = Element::from(Text::new("click me")).on_click(move |mouse| {
            seen.borrow_mut().push((mouse.x, mouse.y));
            Handled::Yes
        });
        ComponentPane::new("clicks", target)
    });
    let _ = terminal(&mut m, 60, 12);
    let area = inside(&m);
    assert!(area.x > 0 || area.y > 0, "the pane is inset: {area:?}");
    m.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x + 2,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(*clicks.borrow(), [(2, 0)]);
}

/// Says whether it draws focus, from its pane's focus.
fn focus_word() -> Element {
    i3tui_kernel::leaf(FocusLeaf).focusable(true)
}

#[derive(Clone, PartialEq)]
struct FocusLeaf;

impl i3tui_kernel::Draw for FocusLeaf {
    fn draw(&self, c: &mut i3tui_kernel::Canvas<'_>, cx: &i3tui_kernel::DrawCx) {
        let word = if cx.focused() { "focused" } else { "resting" };
        c.text(
            (0, 0),
            &i3tui_text::cells::CellStr::new(word),
            Style::default(),
        );
    }
}

#[test]
fn the_pane_s_focus_in_and_out_is_the_kernel_s() {
    let mut m = hosting(|| ComponentPane::new("focus", focus_word()).focus_first());
    assert!(screen(&mut m, 60, 12).contains("focused"));
    press(&mut m, "$mod+Return");
    let drawn = screen(&mut m, 60, 12);
    assert!(drawn.contains("resting"), "{drawn}");
    press(&mut m, "$mod+h");
    let drawn = screen(&mut m, 60, 12);
    assert!(
        drawn.contains("focused") && drawn.contains("resting"),
        "{drawn}"
    );
}

/// Counts its ticks, one a second.
fn ticker(cx: &mut Cx, _: &()) -> Element {
    let count = cx.use_state(|| 0u32);
    let now = cx.use_tick_when(Duration::from_secs(1), true);
    let seen = cx.use_ref(|| now);
    if *seen.borrow() != now {
        *seen.borrow_mut() = now;
        count.set(count.get() + 1);
    }
    Text::new(format!("ticks {}", count.get())).into()
}

#[test]
fn a_due_timer_wakes_the_host_and_draws() {
    let clock = Rc::new(Cell::new(Duration::ZERO));
    let read = Rc::clone(&clock);
    let mut m = hosting(move || {
        let read = Rc::clone(&read);
        ComponentPane::new("ticks", component(ticker, ())).with_clock(Rc::new(move || read.get()))
    });
    assert!(screen(&mut m, 60, 12).contains("ticks 0"));
    let due = m.due().unwrap_or_else(|| panic!("a tick is due"));
    assert!(
        due <= Duration::from_secs(1) && due > Duration::ZERO,
        "{due:?}"
    );
    assert!(!m.stale(), "nothing yet");
    clock.set(Duration::from_millis(1_100));
    assert_eq!(m.due(), Some(Duration::ZERO));
    assert!(m.stale(), "the tick is due");
    assert!(screen(&mut m, 60, 12).contains("ticks 1"));
}

#[test]
fn a_pane_never_drawn_takes_its_due_frame_and_sleeps_again() {
    // A spinner in a hidden tab stayed due, so the host woke for it at
    // once, again and again, and the gallery spun a core.
    let clock = Rc::new(Cell::new(Duration::ZERO));
    let read = Rc::clone(&clock);
    let pane =
        ComponentPane::new("ticks", component(ticker, ())).with_clock(Rc::new(move || read.get()));
    let stale = |pane: &ComponentPane| Component::<i3tui_tiles::NoApp>::stale(pane);
    let due = |pane: &ComponentPane| Component::<i3tui_tiles::NoApp>::due(pane);
    let _ = stale(&pane);
    clock.set(Duration::from_millis(1_100));
    assert_eq!(due(&pane), Some(Duration::ZERO), "the tick is due");
    assert!(stale(&pane), "the tick is due");
    assert!(!stale(&pane), "its frame was taken, though it's not drawn");
    let next = due(&pane).unwrap_or_else(|| panic!("the next tick is due"));
    assert!(next > Duration::ZERO, "{next:?}");
}

/// Its word in the theme's danger colour.
fn swatch(cx: &mut Cx, _: &()) -> Element {
    let theme = use_theme(cx);
    Text::new("swatch")
        .style(Style::default().fg(theme.colour(Role::Danger)))
        .into()
}

#[test]
fn a_theme_change_in_tiling_draws_the_hosted_tree_again() {
    let mut m = hosting(|| ComponentPane::new("theme", component(swatch, ())));
    let colour = |m: &mut Manager| {
        let drawn = terminal(m, 60, 12);
        let area = inside(m);
        drawn.backend().buffer()[(area.x, area.y)].fg
    };
    let tiles = colour(&mut m);
    assert_eq!(tiles, Theme::default().danger.colour());
    let amber = Theme::named("amber").unwrap_or_else(|| panic!("amber is built in"));
    assert_ne!(amber.danger.colour(), tiles, "a theme that differs");
    m.set_theme(amber);
    assert_eq!(colour(&mut m), amber.danger.colour());
}

/// Text in the theme's own colour on its selected ground.
fn on_selected(cx: &mut Cx, _: &()) -> Element {
    let theme = use_theme(cx);
    Text::new("chosen")
        .style(
            Style::default()
                .fg(theme.colour(Role::Text))
                .bg(theme.colour(Role::Selected)),
        )
        .into()
}

#[test]
fn every_theme_s_selected_ground_reads_under_its_text_in_a_hosted_tree() {
    // Tiling's selected colour is a bright chip. Handed to the kernel as
    // it was, a date range drew light text on neon green.
    let mut short = Vec::new();
    for name in i3tui_tiles::THEMES {
        let Some(theme) = Theme::named(name) else {
            continue;
        };
        let mut m = hosting(|| ComponentPane::new("chosen", component(on_selected, ())));
        m.set_theme(theme);
        let drawn = terminal(&mut m, 60, 12);
        let area = inside(&m);
        let cell = &drawn.backend().buffer()[(area.x, area.y)];
        if let (Color::Rgb(..), Color::Rgb(..)) = (cell.fg, cell.bg) {
            let ratio = i3tui_theme::contrast(cell.fg, cell.bg);
            if ratio < 4.5 {
                short.push(format!("{name}: {ratio:.2}:1"));
            }
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn a_hosted_input_s_cursor_lands_in_its_cell_on_the_screen() {
    let mut m = hosting(|| ComponentPane::new("form", Input::new("")).focus_first());
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    type_in(&mut m, "abc");
    let drawn = screen(&mut m, 60, 12);
    let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 60, 12));
    let at = m
        .render(buf.area, &mut buf)
        .unwrap_or_else(|| panic!("a cursor:\n{drawn}"));
    // Just past the c.
    let c = (0..60u16)
        .find(|x| buf[(*x, at.y)].symbol() == "c")
        .unwrap_or_else(|| panic!("abc on the cursor's row:\n{drawn}"));
    assert_eq!(at.x, c + 1, "{drawn}");
    assert_eq!(m.cursor_shape(), i3tui_kernel::CursorShape::Bar);
    // A pane you've left keeps no cursor: the new pane's Input has it,
    // at its own start, right of the first pane.
    press(&mut m, "$mod+Return");
    let _ = screen(&mut m, 60, 12);
    let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 60, 12));
    let now = m
        .render(buf.area, &mut buf)
        .unwrap_or_else(|| panic!("the new pane's cursor"));
    assert!(now.x > at.x, "{now:?} after {at:?}");
}

#[test]
fn a_resize_draws_the_tree_at_the_pane_s_new_size() {
    let mut m = hosting(|| ComponentPane::new("wide", Text::new("x".repeat(200))));
    let narrow = screen(&mut m, 30, 8);
    let wide = screen(&mut m, 80, 8);
    let count = |drawn: &str| drawn.matches('x').count();
    assert!(count(&wide) > count(&narrow) + 40, "{narrow}\n{wide}");
}

/// Says whether its render saw focus, as a Table's border does.
fn watches_focus(cx: &mut Cx, _: &()) -> Element {
    let word = if cx.use_focus().shown() {
        "focused"
    } else {
        "resting"
    };
    Element::from(Text::new(word)).focusable(true)
}

#[test]
fn a_hosted_tree_s_rendered_focus_follows_its_pane_s() {
    // A Table in a pane you'd left still drew its focused border: the
    // pane's focus reached the leaves' draw but not a render's use_focus.
    let mut m = hosting(|| ComponentPane::new("focus", component(watches_focus, ())).focus_first());
    assert!(screen(&mut m, 60, 12).contains("focused"));
    press(&mut m, "$mod+Return");
    let words = |m: &mut Manager| {
        let drawn = screen(m, 60, 12);
        let line = drawn.lines().nth(1).unwrap_or_default().to_owned();
        let words: Vec<String> = line
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        (words, drawn)
    };
    let (seen, drawn) = words(&mut m);
    assert_eq!(seen, ["resting", "focused"], "{drawn}");
    press(&mut m, "$mod+h");
    let (seen, drawn) = words(&mut m);
    assert_eq!(seen, ["focused", "resting"], "{drawn}");
}

/// Panics in its render once a key's pressed, or in the key's handler
/// on `k`.
fn fragile(cx: &mut Cx, _: &()) -> Element {
    let broken = cx.use_state(|| false);
    assert!(!broken.get(), "the render broke");
    Element::from(Text::new("whole"))
        .focusable(true)
        .on_key(move |key: &i3tui_kernel::KeyEvent| {
            assert!(
                key.code != i3tui_kernel::KeyCode::Char('k'),
                "the key broke"
            );
            broken.set(true);
            Handled::Yes
        })
}

#[test]
fn a_hosted_tree_that_panics_fails_in_its_pane_and_tiling_goes_on() {
    for key in ["k", "j"] {
        let mut m = hosting(|| ComponentPane::new("fragile", component(fragile, ())).focus_first());
        assert!(screen(&mut m, 60, 12).contains("whole"));
        press(&mut m, "i");
        press(&mut m, key);
        let drawn = screen(&mut m, 60, 12);
        assert!(drawn.contains("broke"), "{key}: {drawn}");
        press(&mut m, "$mod+Return");
        let drawn = screen(&mut m, 60, 12);
        assert!(drawn.contains("whole"), "{key}: a new pane draws\n{drawn}");
    }
}

/// A press of the left button at `x`, `y` on the screen, and its release.
fn click(m: &mut Manager, x: u16, y: u16) {
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        m.mouse(MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        });
    }
}

#[test]
fn a_click_on_a_pane_you_had_left_reaches_what_is_under_it() {
    // The click focused the pane and went no further, so a button in a
    // pane beside took two clicks.
    let clicks = Rc::new(Cell::new(0u32));
    let seen = Rc::clone(&clicks);
    let mut m = hosting(move || {
        let seen = Rc::clone(&seen);
        let target = Element::from(Text::new("click me")).on_click(move |_| {
            seen.set(seen.get() + 1);
            Handled::Yes
        });
        ComponentPane::new("clicks", target)
    });
    press(&mut m, "$mod+Return");
    let _ = terminal(&mut m, 60, 12);
    let left = m
        .shown(Rect::new(0, 0, 60, 12))
        .into_iter()
        .map(|(_, area)| area)
        .min_by_key(|area| area.x)
        .unwrap_or_else(|| panic!("two panes"));
    let right = m.tree().focused();
    click(&mut m, left.x + 2, left.y);
    assert_ne!(m.tree().focused(), right, "the click focused the left pane");
    assert_eq!(clicks.get(), 1, "and reached its text");
}

/// Two lines, each saying how often the wheel turned over it.
fn wheels(cx: &mut Cx, _: &()) -> Element {
    let top = cx.use_state(|| 0u32);
    let bottom = cx.use_state(|| 0u32);
    let line = |name: &'static str, count: i3tui_kernel::State<u32>| {
        Element::from(Text::new(format!("{name} {}", count.get()))).on_mouse(
            move |mouse: &i3tui_kernel::MouseEvent| {
                if mouse.kind == i3tui_kernel::MouseKind::ScrollDown {
                    count.set(count.get() + 1);
                    return Handled::Yes;
                }
                Handled::No
            },
        )
    };
    Element::from(
        i3tui_kernel::Stack::new()
            .child(line("top", top))
            .child(line("bottom", bottom)),
    )
    .layout(Lines)
}

/// Its children a line each.
struct Lines;

impl i3tui_kernel::Layout for Lines {
    fn measure(
        &self,
        limits: i3tui_kernel::Limits,
        _: &mut i3tui_kernel::Children<'_>,
    ) -> i3tui_kernel::Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut i3tui_kernel::Children<'_>, out: &mut Vec<Rect>) {
        for y in 0..children.len() {
            let y = u16::try_from(y).unwrap_or(u16::MAX);
            out.push(Rect::new(area.x, area.y.saturating_add(y), area.width, 1));
        }
    }
}

#[test]
fn the_wheel_over_a_pane_you_had_left_turns_what_is_under_it() {
    let mut m = hosting(|| ComponentPane::new("wheels", component(wheels, ())));
    press(&mut m, "$mod+Return");
    let _ = terminal(&mut m, 60, 12);
    let left = m
        .shown(Rect::new(0, 0, 60, 12))
        .into_iter()
        .map(|(_, area)| area)
        .min_by_key(|area| area.x)
        .unwrap_or_else(|| panic!("two panes"));
    m.mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: left.x + 1,
        row: left.y + 1,
        modifiers: KeyModifiers::NONE,
    });
    let drawn = screen(&mut m, 60, 12);
    let starts = |n: usize, text: &str| drawn.lines().nth(n).is_some_and(|l| l.starts_with(text));
    assert!(starts(1, "top 0") && !starts(2, "bottom 0"), "{drawn}");
}

/// Says whether the keys that reach it were handed on.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn handed_word(cx: &mut Cx, (): &()) -> Element {
    let handed = cx.use_context::<i3tui_kernel::HandedKeys>().is_some();
    Text::new(if handed { "handed" } else { "own" }).into()
}

#[test]
fn a_hosted_tree_is_told_tiling_kept_its_own_keys() {
    let mut m = hosting(|| ComponentPane::new("keys", component(handed_word, ())));
    let drawn = screen(&mut m, 60, 12);
    assert!(drawn.contains("handed"), "{drawn}");
}

/// The keys the tree says it takes, beyond the pane's keymaps (a linked
/// program's), are listed in help as the pane's own.
#[test]
fn keys_the_tree_tells_are_listed_in_help() {
    fn telling(cx: &mut Cx, (): &()) -> Element {
        if let Some(notes) = cx.peek_context::<i3tui_components::PaneNotes>() {
            notes.set_keys(vec![("g o".to_owned(), "go to the order".to_owned())]);
        }
        Text::new("orders").into()
    }
    let mut m = hosting(|| ComponentPane::new("Orders", component(telling, ())));
    let _ = screen(&mut m, 60, 12);
    let rows = m.help();
    assert!(
        rows.iter()
            .any(|row| row.keys == "g o" && row.does == "go to the order"),
        "{:?}",
        rows.iter().map(|r| (&r.place, &r.keys)).collect::<Vec<_>>()
    );
}

/// A pane of components lists in help the keys of the one with the
/// focus, as a keymap remapped them.
#[test]
fn help_lists_the_focused_components_keys_as_remapped() -> Result<(), i3tui_kernel::BadKey> {
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Button", "press", ["p", "Ctrl-p"])?;
    let mut m = hosting(move || {
        ComponentPane::new(
            "Save",
            i3tui_components::Button::new("Save").autofocus(true),
        )
        .with_keymap(keymap.clone())
        .focus_first()
    });
    let _ = screen(&mut m, 60, 12);
    let _ = screen(&mut m, 60, 12);
    let rows = m.help();
    assert!(
        rows.iter()
            .any(|row| row.keys == "p, Ctrl-p" && row.does == "press it"),
        "{:?}",
        rows.iter().map(|r| (&r.place, &r.keys)).collect::<Vec<_>>()
    );
    Ok(())
}

/// The app's keymap remaps the keys of the components in its panes: the
/// panes open now, and each opened after.
#[test]
fn the_app_s_keymap_remaps_keys_in_every_pane_open_or_opened_after()
-> Result<(), i3tui_kernel::BadKey> {
    let pressed = Rc::new(Cell::new(0));
    let count = Rc::clone(&pressed);
    let mut m = hosting(move || {
        let count = Rc::clone(&count);
        ComponentPane::new(
            "save",
            i3tui_components::Button::new("Save").on_press(move || count.set(count.get() + 1)),
        )
        .focus_first()
    });
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Button", "press", ["p"])?;
    m.set_keymap(keymap);
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    press(&mut m, "Return");
    assert_eq!(pressed.get(), 0, "Enter is taken from it");
    press(&mut m, "p");
    assert_eq!(pressed.get(), 1, "p presses it");
    press(&mut m, "$mod+Return");
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    press(&mut m, "p");
    assert_eq!(pressed.get(), 2, "the pane opened after takes p too");
    Ok(())
}

/// The config's `map` line for a component remaps its keys as an app's
/// `[keys.button]` does, over what the host gave, and a reload takes it.
#[test]
fn a_config_map_line_remaps_a_component_s_keys() {
    let pressed = Rc::new(Cell::new(0));
    let count = Rc::clone(&pressed);
    let mut m = hosting(move || {
        let count = Rc::clone(&count);
        ComponentPane::new(
            "save",
            i3tui_components::Button::new("Save")
                .id("save")
                .on_press(move || count.set(count.get() + 1)),
        )
        .focus_first()
    });
    let mut config = m.config().clone();
    assert!(
        config
            .extend_lines("map button Ctrl+p Space press\n")
            .is_ok()
    );
    m.set_config(config);
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    press(&mut m, "Return");
    assert_eq!(pressed.get(), 0, "Enter is taken from it");
    press(&mut m, "Ctrl+p");
    assert_eq!(pressed.get(), 1, "Ctrl+p presses it");
    // By id, over the kind's.
    let mut config = m.config().clone();
    assert!(config.extend_lines("map id:save x press\n").is_ok());
    m.set_config(config);
    press(&mut m, "x");
    assert_eq!(pressed.get(), 2, "x presses the one with id save");
}

/// Copies `copied` when `c` is pressed, as a table's `y` does.
fn copier(cx: &mut Cx, _: &()) -> Element {
    let clipboard = cx.use_context::<i3tui_kernel::Clipboard>();
    Element::from(Text::new("copy me")).focusable(true).on_key(
        move |key: &i3tui_kernel::KeyEvent| {
            if key.code != i3tui_kernel::KeyCode::Char('c') {
                return Handled::No;
            }
            if let Some(clipboard) = &clipboard {
                clipboard.copy("copied");
            }
            Handled::Yes
        },
    )
}

/// What a component in a pane copies comes out as tiling's copy, for the
/// host to put on the clipboard.
#[test]
fn a_copy_in_a_pane_comes_out_as_tiling_s() {
    let mut m = hosting(|| ComponentPane::new("copier", component(copier, ())).focus_first());
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    let effects = press(&mut m, "c");
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, i3tui_tiles::Effect::Copy(text) if text == "copied")),
        "{effects:?}"
    );
    assert!(
        press(&mut m, "x")
            .iter()
            .all(|e| !matches!(e, i3tui_tiles::Effect::Copy(_)))
    );
}

/// Asks for `https://example.com` in the browser when `o` is pressed, as
/// a link followed does.
fn opener(cx: &mut Cx, _: &()) -> Element {
    let browser = cx.use_context::<i3tui_kernel::Browser>();
    Element::from(Text::new("open me")).focusable(true).on_key(
        move |key: &i3tui_kernel::KeyEvent| {
            if key.code != i3tui_kernel::KeyCode::Char('o') {
                return Handled::No;
            }
            if let Some(browser) = &browser {
                browser.open("https://example.com");
            }
            Handled::Yes
        },
    )
}

/// A URL a component in a pane asks to open comes out as tiling's
/// browse, for the runner to open.
#[test]
fn a_url_asked_for_in_a_pane_comes_out_as_tiling_s_browse() {
    let mut m = hosting(|| ComponentPane::new("opener", component(opener, ())).focus_first());
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    let effects = press(&mut m, "o");
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, i3tui_tiles::Effect::Browse(url) if url == "https://example.com")),
        "{effects:?}"
    );
    assert!(
        press(&mut m, "x")
            .iter()
            .all(|e| !matches!(e, i3tui_tiles::Effect::Browse(_)))
    );
}

/// A box whose keys mean what the key pressed last says: `v` chooses,
/// `t` types, `c` a command, `x` as ever.
fn moody(cx: &mut Cx, _: &()) -> Element {
    use i3tui_kernel::{KeyCode, KeyMode};
    let mode = cx.use_state(|| KeyMode::Normal);
    Element::from(Text::new("moody"))
        .focusable(true)
        .key_mode(Some(mode.get()).filter(|mode| *mode != KeyMode::Normal))
        .on_key(move |key: &i3tui_kernel::KeyEvent| {
            mode.set(match key.code {
                KeyCode::Char('v') => KeyMode::Visual,
                KeyCode::Char('t') => KeyMode::Input,
                KeyCode::Char('c') => KeyMode::Command,
                KeyCode::Char('x') => KeyMode::Normal,
                _ => return Handled::No,
            });
            Handled::Yes
        })
}

fn tell(m: &mut Manager, command: &str) {
    if let Err(err) = m.command(command) {
        panic!("{command}: {err:?}");
    }
}

/// The bar's mode follows the tree in the focused pane, and it's only
/// shown: the keys still go to the tree, and tiling's own mode stays.
#[test]
fn the_mode_shown_follows_the_focused_pane_s_tree() {
    let mut m = hosting(|| ComponentPane::new("moody", component(moody, ())).focus_first());
    let _ = screen(&mut m, 60, 12);
    assert_eq!(m.chip(), "COMMAND");
    press(&mut m, "i");
    let typing = m.mode().to_owned();
    assert_eq!(m.chip(), "INPUT", "tiling's own, the tree in Normal");
    for (key, chip) in [
        ("v", "VISUAL"),
        ("t", "INPUT"),
        ("c", "COMMAND"),
        ("v", "VISUAL"),
    ] {
        press(&mut m, key);
        let drawn = screen(&mut m, 60, 12);
        assert_eq!(m.chip(), chip, "{key}");
        // Its letter, on the status line of a screen this narrow.
        let line = drawn.lines().rfind(|line| !line.trim().is_empty());
        let letter = line.and_then(|line| line.trim_start().chars().next());
        assert_eq!(letter, chip.chars().next(), "{chip} is drawn:\n{drawn}");
        assert_eq!(m.mode(), typing, "{key}: tiling's mode stays");
    }
    // Under tiling's VISUAL it isn't said twice, and in RESIZE tiling
    // has the keys, so it says that.
    tell(&mut m, "mode visual");
    assert_eq!(m.chip(), "VISUAL");
    tell(&mut m, "mode resize");
    assert_eq!(m.chip(), "RESIZE");
    tell(&mut m, "mode input");
    press(&mut m, "x");
    let _ = screen(&mut m, 60, 12);
    assert_eq!(m.chip(), "INPUT");
    // Another pane, its tree as ever, has its own.
    press(&mut m, "v");
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "$mod+Return");
    let _ = screen(&mut m, 60, 12);
    assert_ne!(m.chip(), "VISUAL");
}

/// Back in COMMAND `h j k l` are tiling's, so it says COMMAND though the
/// tree is still choosing: `VISUAL` there named who didn't get the keys.
#[test]
fn in_command_the_mode_shown_is_tiling_s() {
    let mut m = hosting(|| ComponentPane::new("moody", component(moody, ())).focus_first());
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    press(&mut m, "v");
    let _ = screen(&mut m, 60, 12);
    assert_eq!(m.chip(), "VISUAL");
    press(&mut m, "$mod+i");
    let _ = screen(&mut m, 60, 12);
    assert_eq!(m.mode(), i3tui_tiles::config::DEFAULT_MODE);
    assert_eq!(m.chip(), "COMMAND");
    // The tree is as it was, and has the keys again in INPUT.
    press(&mut m, "i");
    let _ = screen(&mut m, 60, 12);
    assert_eq!(m.chip(), "VISUAL");
}

/// Copies and opens a page when clicked, as a link does.
fn clicker(cx: &mut Cx, _: &()) -> Element {
    let browser = cx.use_context::<i3tui_kernel::Browser>();
    Element::from(Text::new("click me"))
        .focusable(true)
        .on_mouse(move |mouse: &i3tui_kernel::MouseEvent| {
            if mouse.kind != i3tui_kernel::MouseKind::Up {
                return Handled::No;
            }
            if let Some(browser) = &browser {
                browser.open("https://example.com");
            }
            Handled::Yes
        })
}

/// In a pane focused already a click's link waited for the next key.
#[test]
fn a_link_clicked_in_the_focused_pane_opens_at_once() {
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    let mut m = hosting(|| ComponentPane::new("clicker", component(clicker, ())).focus_first());
    let _ = screen(&mut m, 60, 12);
    press(&mut m, "i");
    let _ = screen(&mut m, 60, 12);
    let at = inside(&m);
    let mut effects = Vec::new();
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        effects.extend(m.mouse(MouseEvent {
            kind,
            column: at.x,
            row: at.y,
            modifiers: KeyModifiers::NONE,
        }));
    }
    let opened = |effects: &[i3tui_tiles::Effect]| {
        let browse = |e: &&i3tui_tiles::Effect| matches!(e, i3tui_tiles::Effect::Browse(_));
        effects.iter().filter(browse).count()
    };
    assert_eq!(opened(&effects), 1, "{effects:?}");
    assert_eq!(opened(&press(&mut m, "x")), 0, "and not again");
}
