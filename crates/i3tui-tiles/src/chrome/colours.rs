//! The Colours tab of the settings overlay: every role with a swatch,
//! its hex and its contrast, edited with the change shown at once.
//!
//! `Enter` edits a role's hex (or `transparent`, the terminal's own
//! colour, as the config's `client.ROLE transparent`), `t` cycles the named themes, `r` puts a
//! role back to its theme's colour. Nothing is kept until `Ctrl+s`,
//! which keeps them for the session (over the config, read again or
//! not) and says the config's lines that keep them for good; leaving any
//! other way puts the colours back as they were, or as a config read
//! again while it was open has them.

use std::collections::BTreeMap;

use ratatui::layout::{Position, Rect};
use ratatui::style::Color;
use ratatui::text::{Line, Span};

use super::{Input, NavKeys, list};
use crate::app::App;
use crate::config::{Rgb, Role, THEMES};
use crate::keys::{Chord, Key};
use crate::manager::Manager;
use crate::text::{cells, fit, width};
use crate::theme::{Theme, contrast};

/// What a key in the tab comes to.
pub(crate) enum Step {
    /// Stays open.
    Stay,
    /// Kept: the overlay closes.
    Kept,
}

/// What a role is set to: a colour, or the terminal's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Paint {
    /// A colour of its own.
    Rgb(Rgb),
    /// The terminal's own colour (`transparent`).
    Clear,
}

impl Paint {
    /// What is typed: `#rrggbb`, or the words the config takes for the
    /// terminal's own (`transparent`, `none`, `default`).
    fn read(text: &str) -> Option<Self> {
        match text {
            "transparent" | "none" | "default" => Some(Self::Clear),
            hex => hex.parse().ok().map(Self::Rgb),
        }
    }
}

impl std::fmt::Display for Paint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rgb(rgb) => write!(f, "{rgb}"),
            Self::Clear => f.write_str("transparent"),
        }
    }
}

/// The tab's state while the overlay is open.
pub(crate) struct Colours {
    /// The colours when the overlay opened, put back unless kept: those
    /// of a config read since, when one was.
    before: Theme,
    /// The colours the tab last put on the screen: others there now were
    /// put by a config read again while it was open.
    shown: Theme,
    /// The theme `t` chose, when it did.
    theme: Option<&'static str>,
    /// The colours the config gives (its theme and `client.*` lines): a
    /// role reset (`r`) shows this, as `Ctrl+s` then keeps it.
    configured: Theme,
    /// Each role changed: what it is set to, or none to reset it.
    changed: BTreeMap<Role, Option<Paint>>,
    /// The role under the cursor.
    on: usize,
    /// The first role in view, kept while the cursor's is in sight.
    top: usize,
    /// The hex being typed, and why the last one did not read.
    editing: Option<(Input, Option<String>)>,
    /// Whether `Ctrl+s` kept the changes.
    kept: bool,
    /// The navigation's pending `g`.
    nav: NavKeys,
}

/// A colour as `#rrggbb`, or what it is when it has no red, green and
/// blue (`NO_COLOR`).
fn hex(colour: Color) -> String {
    match colour {
        Color::Rgb(r, g, b) => Rgb(r, g, b).to_string(),
        other => format!("{other:?}").to_lowercase(),
    }
}

impl Colours {
    /// The tab over `manager`'s colours now.
    pub(crate) fn of<A: App>(manager: &Manager<A>) -> Self {
        Self {
            before: *manager.theme(),
            shown: *manager.theme(),
            theme: None,
            configured: manager.reset_theme(),
            changed: BTreeMap::new(),
            on: 0,
            top: 0,
            editing: None,
            kept: false,
            nav: NavKeys::default(),
        }
    }

    /// The roles, in the config's order.
    fn roles() -> Vec<Role> {
        Role::all().collect()
    }

    /// The theme the tab shows: the one `t` chose (else the one open),
    /// with the roles changed over it, the glyphs and lines kept.
    fn draft(&self) -> Theme {
        let base = self
            .theme
            .and_then(Theme::named)
            .map_or(self.before, |named| {
                named
                    .with_glyphs(self.before.glyphs)
                    .with_lines(self.before.line_style)
            });
        // A role reset is the theme `t` chose, else the config's.
        let reset = self.theme.and_then(Theme::named).unwrap_or(self.configured);
        let mut theme = base;
        for (role, paint) in &self.changed {
            let colour = match paint {
                Some(Paint::Rgb(Rgb(r, g, b))) => Color::Rgb(*r, *g, *b),
                Some(Paint::Clear) => Color::Reset,
                None => reset.colour(*role),
            };
            theme = match colour {
                Color::Rgb(r, g, b) => theme.with_colours([(role, &Rgb(r, g, b))]),
                Color::Reset => theme.with_clear([role]),
                _ => theme,
            };
        }
        theme
    }

    /// Shows the draft on the screen at once.
    fn preview<A: App>(&mut self, manager: &mut Manager<A>) {
        self.shown = self.draft();
        manager.set_theme(self.shown);
    }

    /// Over the colours of a config read again (or a theme the host set)
    /// while the tab was open, if one was: they are what it changes, what
    /// it puts back, and what it draws.
    pub(crate) fn rebase<A: App>(&mut self, manager: &Manager<A>) {
        if *manager.theme() != self.shown {
            self.before = *manager.theme();
            self.shown = self.before;
            self.configured = manager.reset_theme();
        }
    }

    /// The next named theme after the one shown.
    fn next_theme(&self) -> &'static str {
        let shown = self.draft();
        let at = THEMES.iter().position(|name| {
            Theme::named(name)
                .is_some_and(|named| named.ground == shown.ground && named.focused == shown.focused)
        });
        at.map_or(THEMES[0], |at| THEMES[(at + 1) % THEMES.len()])
    }

    /// A key; `Kept` once `Ctrl+s` has kept the changes.
    pub(crate) fn key<A: App>(&mut self, chord: Chord, manager: &mut Manager<A>) -> Step {
        self.rebase(manager);
        if let Some((input, why)) = &mut self.editing {
            match chord.key {
                Key::Enter => match Paint::read(input.text().trim()) {
                    Some(paint) => {
                        if let Some(role) = Self::roles().get(self.on) {
                            self.changed.insert(*role, Some(paint));
                        }
                        self.editing = None;
                        self.preview(manager);
                    }
                    None => {
                        *why = Some(format!(
                            "{:?} is not a colour: write #rrggbb or transparent",
                            input.text().trim()
                        ));
                    }
                },
                Key::Esc => self.editing = None,
                _ => {
                    input.key(chord);
                    *why = None;
                }
            }
            return Step::Stay;
        }
        let roles = Self::roles();
        match chord.key {
            Key::Char('s') if chord.ctrl => {
                self.keep(manager);
                return Step::Kept;
            }
            Key::Enter | Key::Char('i') => {
                // The terminal's own colour is `transparent`.
                let now = roles
                    .get(self.on)
                    .and_then(|role| match self.draft().colour(*role) {
                        Color::Reset => Some("transparent".to_owned()),
                        colour @ Color::Rgb(..) => Some(hex(colour)),
                        _ => None,
                    });
                self.editing = Some((Input::of(&now.unwrap_or_default()), None));
            }
            Key::Char('t') => {
                self.theme = Some(self.next_theme());
                self.changed.clear();
                self.preview(manager);
            }
            Key::Char('r') => {
                if let Some(role) = roles.get(self.on) {
                    self.changed.insert(*role, None);
                    self.preview(manager);
                }
            }
            _ => {
                if let Some(on) = self
                    .nav
                    .read(chord, false)
                    .and_then(|nav| nav.moved(self.on, roles.len(), 12))
                {
                    self.on = on;
                }
            }
        }
        Step::Stay
    }

    /// Keeps the changes for the session (a reload keeps them too), and
    /// says the config's lines that keep them for good.
    fn keep<A: App>(&mut self, manager: &mut Manager<A>) {
        manager.keep_colours(self.theme, &self.changed);
        let mut lines: Vec<String> = self
            .theme
            .map(|theme| format!("theme {theme}"))
            .into_iter()
            .collect();
        lines.extend(self.changed.iter().filter_map(|(role, colour)| {
            colour.map(|paint| format!("client.{} {paint}", role.name()))
        }));
        if !lines.is_empty() {
            manager.say(format!(
                "kept for this session; for good, in the config: {}",
                lines.join(" · ")
            ));
        }
        self.kept = true;
    }

    /// The overlay is going: unless kept, the colours as they were.
    pub(crate) fn closed<A: App>(&mut self, manager: &mut Manager<A>) {
        self.rebase(manager);
        if !self.kept {
            manager.set_theme(self.before);
        }
    }

    /// Whether a hex is being typed (Esc then ends that, not the overlay).
    pub(crate) const fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// Draws the tab in `area`; gives the cursor while a hex is typed.
    pub(crate) fn draw(
        &mut self,
        area: Rect,
        theme: &Theme,
        buf: &mut super::Canvas<'_>,
    ) -> Option<Position> {
        let draft = self.draft();
        let roles = Self::roles();
        let height = usize::from(area.height);
        // The cursor's row kept in view, under the head line.
        let top = super::list::in_sight(self.top, self.on, roles.len(), height.saturating_sub(1));
        self.top = top;
        let named = self
            .theme
            .map_or_else(String::new, |name| format!(" · theme {name}"));
        let head = format!(
            "{} roles{named} · Enter edits · t theme · r reset · Ctrl+s keeps · Esc",
            roles.len()
        );
        list::line(&fit(&head, usize::from(area.width)), area, theme.dim(), buf);
        let mut cursor = None;
        for (index, role) in roles.iter().enumerate().skip(top) {
            let y = area.y + 1 + u16::try_from(index - top).unwrap_or(u16::MAX);
            if y >= area.y + area.height {
                break;
            }
            let colour = draft.colour(*role);
            let said = draft.contrast_issue(*role).map_or_else(
                || match role {
                    Role::Ground | Role::Bar => String::new(),
                    // The terminal's own colour: nothing to measure.
                    _ if colour == Color::Reset || draft.ground.colour() == Color::Reset => {
                        String::new()
                    }
                    _ => format!("{:.1}:1", contrast(colour, draft.ground.colour())),
                },
                |issue| format!("⚠ {issue}"),
            );
            let mark = if self.changed.contains_key(role) {
                "*"
            } else {
                " "
            };
            let on = index == self.on;
            let style = if on {
                theme.selected_row()
            } else {
                theme.plain()
            };
            let row = Rect::new(area.x, y, area.width, 1);
            let line = Line::from(vec![
                Span::styled(format!(" {}", crate::text::pad(role.name(), 11)), style),
                Span::styled("███", ratatui::style::Style::default().fg(colour)),
                Span::styled(format!(" {}{mark} {said}", hex(colour)), style),
            ]);
            crate::text::put_line(buf, row.x, row.y, &line, row.width);
            if on && let Some((input, why)) = &self.editing {
                // The row's swatch, hex and contrast go: the typing alone.
                let room = usize::from(row.width);
                crate::text::put(buf, row.x, row.y, " ".repeat(room), room, theme.plain());
                let hint = why
                    .as_deref()
                    .unwrap_or("#rrggbb or transparent · Enter sets · Esc");
                cursor = Some(list::input(
                    &format!(" {}: ", role.name()),
                    input,
                    hint,
                    row,
                    theme,
                    buf,
                ));
                // With nothing typed it is the placeholder already; else it
                // goes after what is typed, measured as drawn.
                if let Some(why) = why
                    && !input.is_empty()
                {
                    let prompt = width(&format!(" {}: ", role.name()));
                    let (shown, _) =
                        crate::text::shown(input, usize::from(row.width).saturating_sub(prompt));
                    let used = prompt + width(&shown) + 1;
                    let room = usize::from(row.width).saturating_sub(used);
                    let x = row.x + cells(used.min(usize::from(row.width)));
                    crate::text::put(buf, x, row.y, fit(why, room), room, theme.dim());
                }
            }
        }
        cursor
    }
}
