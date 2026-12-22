//! The Colours tab of the settings overlay: every role with a swatch,
//! its hex and its contrast, edited with the change shown at once.
//!
//! `Enter` edits a role's hex (or `transparent`, the terminal's own
//! colour, as the config's `client.ROLE transparent`), `t` cycles the named themes, `r` puts a
//! role back to its theme's colour. Nothing is kept until `Ctrl+s`,
//! which keeps them for the session (over the config, read again or
//! not) and says the config's lines that keep them for good; leaving any
//! other way drops the draft. The tab holds only what was picked: the
//! manager shows it over the colours in force ([`crate::theme::shown_theme`]),
//! so a config read again while it is open shows at once.

use std::collections::BTreeMap;

use ratatui::style::Color;

use super::finder::FinderRow;
use super::{Input, NavKeys};
use crate::app::App;
use crate::config::{Rgb, Role, THEMES};
use crate::keys::{Chord, Key};
use crate::manager::Manager;
use crate::theme::{Picks, Source, Theme, contrast};

/// The swatch drawn before each role, in the role's colour.
pub(crate) const SWATCH: &str = "███";

/// A tab as the settings' finder shows it: its rows, the colour each
/// marked one is drawn in, the row on, and what's typed.
pub(crate) struct Shown {
    pub(crate) rows: Vec<FinderRow>,
    /// Each row's name and its colour, for its swatch or dot.
    pub(crate) swatches: Vec<(String, Color)>,
    pub(crate) on: usize,
    pub(crate) title: String,
    /// The prompt's line while nothing is typed: the keys.
    pub(crate) hint: String,
    pub(crate) typing: Option<Typing>,
}

/// What's typed in the prompt: a label, a colour.
pub(crate) struct Typing {
    pub(crate) title: String,
    pub(crate) text: String,
    /// Where the cursor is: the cells of the text before it.
    pub(crate) cursor: usize,
    /// Shown while nothing is typed.
    pub(crate) hint: String,
    /// Why the last one typed didn't read, under it all.
    pub(crate) why: Option<String>,
}

/// What a key in the tab comes to.
pub(crate) enum Step {
    /// Stays open.
    Stay,
    /// Kept: the overlay closes.
    Kept,
}

/// The tab's state while the overlay is open.
pub(crate) struct Colours {
    /// The theme `t` chose, when it did.
    theme: Option<&'static str>,
    /// Each role changed: what it is set to, or none to reset it.
    changed: BTreeMap<Role, Option<Source>>,
    /// The role under the cursor.
    on: usize,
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
    /// The tab, nothing picked yet.
    pub(crate) fn new() -> Self {
        Self {
            theme: None,
            changed: BTreeMap::new(),
            on: 0,
            editing: None,
            kept: false,
            nav: NavKeys::default(),
        }
    }

    /// The roles, in the config's order.
    fn roles() -> Vec<Role> {
        Role::all().collect()
    }

    /// What the tab has picked.
    fn picks(&self) -> Picks {
        Picks {
            named: self.theme.map(str::to_owned),
            roles: self.changed.clone(),
        }
    }

    /// Shows the draft on the screen at once.
    fn preview<A: App>(&self, manager: &mut Manager<A>) {
        manager.show_draft(Some(self.picks()));
    }

    /// The next named theme after the one shown. A name that only
    /// renames a later one (`i3tui` is `tron`) is skipped, or `t` would
    /// seem to do nothing.
    fn next_theme(shown: &Theme) -> &'static str {
        let cycle: Vec<&'static str> = THEMES
            .iter()
            .enumerate()
            .filter(|(at, name)| {
                let theme = Theme::named(name);
                !THEMES[at + 1..]
                    .iter()
                    .any(|later| Theme::named(later) == theme)
            })
            .map(|(_, name)| *name)
            .collect();
        let at = cycle.iter().position(|name| {
            Theme::named(name)
                .is_some_and(|named| named.ground == shown.ground && named.focused == shown.focused)
        });
        at.map_or(cycle[0], |at| cycle[(at + 1) % cycle.len()])
    }

    /// A key; `Kept` once `Ctrl+s` has kept the changes.
    pub(crate) fn key<A: App>(&mut self, chord: Chord, manager: &mut Manager<A>) -> Step {
        if let Some((input, why)) = &mut self.editing {
            match chord.key {
                // A palette colour's name isn't taken: `Ctrl+s` says the
                // config's lines that keep the picks, and `client.ROLE`
                // takes only a colour.
                Key::Enter => match Source::read(input.text().trim())
                    .filter(|source| !matches!(source, Source::Palette(_)))
                {
                    Some(source) => {
                        if let Some(role) = Self::roles().get(self.on) {
                            self.changed.insert(*role, Some(source));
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
                    .and_then(|role| match manager.theme().colour(*role) {
                        Color::Reset => Some("transparent".to_owned()),
                        colour @ Color::Rgb(..) => Some(hex(colour)),
                        _ => None,
                    });
                self.editing = Some((Input::of(&now.unwrap_or_default()), None));
            }
            Key::Char('t') => {
                self.theme = Some(Self::next_theme(manager.theme()));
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
        manager.keep_colours(&self.picks());
        let mut lines: Vec<String> = self
            .theme
            .map(|theme| format!("theme {theme}"))
            .into_iter()
            .collect();
        lines.extend(self.changed.iter().filter_map(|(role, colour)| {
            colour.map(|source| format!("client.{} {source}", role.name()))
        }));
        if !lines.is_empty() {
            manager.say(format!(
                "kept for this session; for good, in the config: {}",
                lines.join(" · ")
            ));
        }
        self.kept = true;
    }

    /// The overlay is going: unless kept, the draft goes with it.
    pub(crate) fn closed<A: App>(&self, manager: &mut Manager<A>) {
        if !self.kept {
            manager.show_draft(None);
        }
    }

    /// What it shows and has not kept.
    pub(crate) fn draft(&self) -> Option<Picks> {
        (!self.kept).then(|| self.picks())
    }

    /// Whether a hex is being typed (Esc then ends that, not the overlay).
    pub(crate) const fn editing(&self) -> bool {
        self.editing.is_some()
    }

    /// The tab as the settings' finder shows it.
    pub(crate) fn shown(&self, draft: &Theme) -> Shown {
        let roles = Self::roles();
        let rows = roles
            .iter()
            .map(|role| {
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
                    ""
                };
                FinderRow {
                    text: format!("{SWATCH} {}", role.name()),
                    hits: Vec::new(),
                    detail: format!("{}{mark} {said}", hex(colour))
                        .trim_end()
                        .to_owned(),
                    chip: None,
                    variant: None,
                }
            })
            .collect();
        let swatches = roles
            .iter()
            .map(|role| (role.name().to_owned(), draft.colour(*role)))
            .collect();
        let named = self
            .theme
            .map_or_else(String::new, |name| format!(" · theme {name}"));
        let typing = self.editing.as_ref().map(|(input, why)| Typing {
            title: format!(
                "Settings · {} colour",
                roles.get(self.on).map_or("", |role| role.name())
            ),
            text: input.text().to_owned(),
            cursor: i3tui_text::cells::width(input.split().0).count(),
            hint: "#rrggbb or transparent · Enter sets · Esc".to_owned(),
            why: why.clone(),
        });
        Shown {
            rows,
            swatches,
            on: self.on,
            title: format!("Settings · Colours{named}"),
            hint: "Enter edits · t theme · r reset · Ctrl+s keeps · Tab · Esc".to_owned(),
            typing,
        }
    }

    /// The cursor put on role `on`, by a click; not while a hex is typed.
    pub(crate) fn set_on(&mut self, on: usize) {
        if self.editing.is_none() && on < Self::roles().len() {
            self.on = on;
        }
    }
}
