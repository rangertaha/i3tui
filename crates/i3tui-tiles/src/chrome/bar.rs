//! The bar, lean: the workspace menu's name (`≡`) at its left end,
//! then the workspaces, the time near its right end (the notices not
//! seen before it while there are any), and, when the screen has no
//! status line of its own to say it, the mode right of the time, in its
//! colour. The focused pane and what is said of it are each
//! pane's own status line's (`statusline.rs`).

use i3tui_components::{NavLink, Navbar};
use i3tui_kernel::{Canvas as KCanvas, Draw, DrawCx, Element, Limits, Size, leaf};
use i3tui_layout::Breakpoint;
use i3tui_text::cells::CellStr;
use i3tui_theme::Variant;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::app::App;
use crate::chrome::Canvas;
use crate::chrome::hosted::Hosted;
use crate::manager::{Manager, Target};
use crate::theme::Theme;
use i3tui_text::cells::width;

/// A mode's first letter, upper case (C, I, V, R; a config mode's own):
/// the bar's word for it, the colour telling the rest.
fn first_letter(word: &str) -> String {
    word.chars()
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect()
}

/// Draws the bar in `area` as a Navbar, each chip recorded for a click
/// to land on.
pub(crate) fn draw<A: App>(
    manager: &Manager<A>,
    area: Rect,
    status_says_mode: bool,
    theme: &Theme,
    buf: &mut Canvas<'_>,
) {
    if area.is_empty() {
        return;
    }
    let ends = Ends::of(manager, status_says_mode, theme);
    let menu = crate::text::printable(&manager.menu_name()).into_owned();
    // The workspaces' room: less the bar's ends, the menu's name and the gap after
    // it, and the right's.
    let room = area
        .width
        .saturating_sub(1 + width(&menu).get() + 3 + ends.wide() + 1);
    let tree = manager.tree();
    let names: Vec<(u16, String)> = tree
        .workspaces()
        .map(|(n, ws)| (n, chip_name(manager, n, &ws.name)))
        .collect();
    let skip = chips_hidden(&names, tree.current(), room);
    let links: Vec<Space> = names
        .into_iter()
        .skip(skip)
        .map(|(n, name)| {
            // A workspace weighed: its errors in the danger colour, its
            // matches of the watch in the info one, from anywhere.
            let variant = if manager.workspace_danger(n) > 0 {
                Some(Variant::Danger)
            } else if manager.workspace_weight(n, crate::manager::Signal::Matches) > 0 {
                Some(Variant::Info)
            } else {
                None
            };
            Space {
                n,
                label: name.trim().to_owned(),
                on: n == tree.current(),
                variant,
            }
        })
        .collect();
    // Each end whole or not at all, a time cut to ` 2` reading as a
    // workspace: the notices give way first, then the time, the mode last.
    let used = 1
        + width(&menu).get()
        + 3
        + 1
        + links
            .iter()
            .map(|space| width(&space.label).get() + 2)
            .sum::<u16>();
    let ends = ends.fit(area.width.saturating_sub(used));
    let notices = ends.notices.clone();
    let view = BarView {
        menu: menu.clone(),
        links: links.clone(),
        ends,
    };
    let smooth = manager.smooth();
    let mut host = manager.bar_host.borrow_mut();
    let host = match host.as_mut() {
        Some(host) => {
            host.set(view);
            host
        }
        None => host.insert(Hosted::new(BarView::tree, view).opaque()),
    };
    host.draw(area, theme, smooth, buf);
    // What a click lands on, found where the Navbar drew it.
    let row = Row::of(buf, area);
    if let Some(at) = row.find(&menu, area.x) {
        buf.target(Rect::new(at, area.y, width(&menu).get(), 1), Target::Menu);
    }
    let mut from = area.x;
    for space in &links {
        let label = format!(" {} ", space.label);
        if let Some(at) = row.find(&label, from) {
            let wide = width(&label).get();
            buf.target(Rect::new(at, area.y, wide, 1), Target::Workspace(space.n));
            from = at + wide;
        }
    }
    if !notices.is_empty()
        && let Some(at) = row.find(&notices, from)
    {
        buf.target(
            Rect::new(at, area.y, width(&notices).get(), 1),
            Target::Notices,
        );
    }
}

/// A row of the screen as drawn, to find a chip's place in.
struct Row(Vec<(u16, String)>);

impl Row {
    fn of(buf: &Canvas<'_>, area: Rect) -> Self {
        Self(
            (area.x..area.right())
                .filter_map(|x| {
                    buf.cell((x, area.y))
                        .map(|cell| (x, cell.symbol().to_owned()))
                })
                .collect(),
        )
    }

    /// Where `text` starts, from column `from` on.
    fn find(&self, text: &str, from: u16) -> Option<u16> {
        let start = self.0.iter().position(|(x, _)| *x >= from)?;
        (start..self.0.len()).find_map(|at| self.shows(text, at).then_some(self.0[at].0))
    }

    /// Whether `text` is drawn from cell `at` on. A wide character is in
    /// the first of its cells, the others passed over.
    fn shows(&self, mut text: &str, mut at: usize) -> bool {
        while !text.is_empty() {
            let Some((_, cell)) = self.0.get(at).filter(|(_, cell)| !cell.is_empty()) else {
                return false;
            };
            let Some(rest) = text.strip_prefix(cell.as_str()) else {
                return false;
            };
            text = rest;
            at += usize::from(width(cell).get().max(1));
        }
        true
    }
}

/// A workspace as the bar shows it.
#[derive(Clone, PartialEq)]
struct Space {
    n: u16,
    label: String,
    on: bool,
    variant: Option<Variant>,
}

/// What the bar shows.
#[derive(Clone, PartialEq)]
pub(crate) struct BarView {
    menu: String,
    links: Vec<Space>,
    ends: Ends,
}

impl BarView {
    fn tree(&self, _: &super::hosted::Outbox<()>) -> Element {
        self.links
            .iter()
            .fold(
                Navbar::new()
                    .brand(self.menu.clone())
                    .collapse_below(Breakpoint::Xs)
                    .end(leaf(self.ends.clone())),
                |bar, space| {
                    let link = NavLink::new(space.label.clone()).active(space.on);
                    bar.item(match space.variant {
                        Some(variant) => link.variant(variant),
                        None => link,
                    })
                },
            )
            .into()
    }
}

/// The bar's right: the notices not seen, the time, the mode.
#[derive(Clone, PartialEq)]
struct Ends {
    notices: String,
    notices_style: Style,
    clock: String,
    mode: String,
    mode_style: Style,
}

impl Ends {
    /// The notices not seen, the time, and the mode, in its colour, while
    /// the screen's status line doesn't say it.
    fn of<A: App>(manager: &Manager<A>, status_says_mode: bool, theme: &Theme) -> Self {
        let (unseen, level) = manager.unseen_notices();
        let notices = if unseen == 0 {
            String::new()
        } else {
            format!(" ⚑{unseen} ")
        };
        let notices_colour = match level {
            Some(crate::command::Level::Error) => theme.danger,
            Some(crate::command::Level::Warn) => theme.warning,
            _ => theme.info,
        };
        let word = manager.chip();
        let mode = if status_says_mode {
            String::new()
        } else {
            format!(" {} ", first_letter(&word))
        };
        Self {
            notices,
            notices_style: Theme::chip(notices_colour),
            clock: clock_text(manager),
            mode,
            mode_style: mode_style(manager, &word, theme),
        }
    }

    /// These in `left` cells, each whole or not at all: the notices give
    /// way first, then the time, the mode last.
    fn fit(mut self, left: u16) -> Self {
        if self.wide() > left {
            self.notices.clear();
        }
        if self.wide() > left {
            self.clock.clear();
        }
        if self.wide() > left {
            self.mode.clear();
        }
        self
    }

    fn wide(&self) -> u16 {
        width(&self.notices).get() + width(&self.clock).get() + width(&self.mode).get()
    }
}

impl Draw for Ends {
    fn draw(&self, c: &mut KCanvas<'_>, _: &DrawCx) {
        let x = c
            .text((0, 0), &CellStr::new(&self.notices), self.notices_style)
            .get();
        let x = x + c
            .text((x, 0), &CellStr::new(&self.clock), Style::new())
            .get();
        c.text((x, 0), &CellStr::new(&self.mode), self.mode_style);
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: self.wide(),
            height: 1,
        })
    }
}

/// How many of the workspaces' chips `names` give way at the left so
/// that the one showing (`current`) fits in `room` cells.
fn chips_hidden(names: &[(u16, String)], current: u16, room: u16) -> usize {
    let Some(current) = names.iter().position(|(n, _)| *n == current) else {
        return 0;
    };
    let mut wide: usize = names[..=current]
        .iter()
        .map(|(_, name)| width(name).count())
        .sum();
    let mut skip = 0;
    while skip < current && wide > usize::from(room) {
        wide -= width(&names[skip].1).count();
        skip += 1;
    }
    skip
}

/// The bar's time, and before it how long the focused pane's command
/// has run (no mark: ` 1m05s 12:14 `); empty with neither.
fn clock_text<A: App>(manager: &Manager<A>) -> String {
    let time = manager.clock();
    let running = manager
        .tree()
        .focused()
        .and_then(|id| crate::render::placed_running(manager, id));
    match (running, time.is_empty()) {
        (Some(running), false) => format!(" {running} {time} "),
        (Some(running), true) => format!(" {running} "),
        (None, false) => format!(" {time} "),
        (None, true) => String::new(),
    }
}

/// The chip's style for the mode's `word`, on the bar and on a pane's
/// status line alike: COMMAND in the accent, typing modes and every
/// overlay in the indicator, the rest in their own colour.
pub(crate) fn mode_style<A: App>(
    manager: &Manager<A>,
    word: &str,
    theme: &Theme,
) -> ratatui::style::Style {
    // Any overlay taking the keys, whatever its word (HELP, MENU, a
    // chooser's), as the typing modes are.
    if manager.overlay_open() {
        return Theme::chip(theme.indicator);
    }
    match word {
        "COMMAND" => Theme::chip(theme.focused),
        "INPUT" | "PREFIX" => Theme::chip(theme.indicator),
        _ => Theme::chip(manager.mode_colour().unwrap_or(theme.mode.colour())),
    }
}

/// A workspace's chip: its number and name, a dot when a pane on it
/// has new rows out of sight, its errors (`✗2`) and its matches of the
/// watch not seen (`◆3`), never shown by a colour alone.
fn chip_name<A: App>(manager: &Manager<A>, n: u16, name: &str) -> String {
    let dot = if n != manager.tree().current() && manager.workspace_has_new(n) {
        "•"
    } else {
        ""
    };
    let errors = manager.workspace_errors(n);
    let matches = manager.workspace_weight(n, crate::manager::Signal::Matches);
    let errors = if errors > 0 {
        format!("✗{errors}")
    } else {
        String::new()
    };
    let matches = if matches > 0 {
        format!("◆{matches}")
    } else {
        String::new()
    };
    let notices = if manager.workspace_weight(n, crate::manager::Signal::Notices) > 0 {
        "⚑"
    } else {
        ""
    };
    let progress = manager
        .workspace_progress(n)
        .map_or_else(String::new, |progress| format!("·{}", progress.text()));
    let dot = format!("{dot}{errors}{matches}{notices}{progress}");
    // Measured as drawn: a control character in a name takes no cell.
    let name = crate::text::printable(name);
    if name.is_empty() {
        format!(" {n}{dot} ")
    } else {
        format!(" {n}:{name}{dot} ")
    }
}

/// What the bar's chip says: `PREFIX` while the prefix waits for its
/// key, what the open overlay says, else the mode that is on (`COMMAND`,
/// `INPUT`, `VISUAL`, a config's own); the focused pane's mode when that
/// is not the pane's first (a field's `INPUT`), under VISUAL for its
/// reading mode: `VISUAL › SCROLL`.
pub(crate) fn chip(
    mode: &str,
    prefix_pending: bool,
    overlay: Option<&'static str>,
    pane: Option<&str>,
) -> String {
    if prefix_pending {
        return "PREFIX".to_owned();
    }
    if let Some(overlay) = overlay {
        return overlay.to_owned();
    }
    let word = crate::config::mode_word(mode);
    match pane {
        // A pane's reading mode, below VISUAL.
        Some(pane) if mode == crate::config::VISUAL_MODE => format!("{word} › {pane}"),
        // A pane in a mode of its own (a field taking text) says that.
        Some(pane) => pane.to_owned(),
        None => word,
    }
}
