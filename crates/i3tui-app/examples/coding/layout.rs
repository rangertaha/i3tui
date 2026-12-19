//! Where each pane goes at each width. The panes are built elsewhere and
//! handed in, so the live app and its picture lay out the same way.
//!
//! - `lg` and up: the files and search on the left, the editor or the
//!   preview under a tab row in the middle, the file's diff over the
//!   build log on the right, the terminal along the bottom.
//! - `md`: the files and search on the left, and the editor, diff,
//!   preview and build log as four tabs beside them.
//! - `sm` and `xs`: one pane at a time, every pane a tab.
//!
//! Every pane is always in the tree, hidden when it isn't shown, so the
//! shell and the editor keep running as the terminal narrows and widens.
//! The terminal is squashed rather than hidden, see [`screen`].

use std::rc::Rc;

use i3tui_components::{Badge, Card, Nav, Navbar, Spinner, TabStyle};
use i3tui_kernel::{Children, Element, Layout, Limits, Size, Stack, Text};
use i3tui_layout::{Breakpoint, Col, Row};
use i3tui_theme::{Role, Theme, Variant};
use ratatui::layout::Rect;
use ratatui::style::Style;

/// A pane you can switch to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pane {
    Files,
    Search,
    Editor,
    Diff,
    Preview,
    Build,
    Terminal,
}

impl Pane {
    /// Every pane, in the order `Alt+1` to `Alt+7` pick them.
    pub(crate) const ALL: [Self; 7] = [
        Self::Files,
        Self::Search,
        Self::Editor,
        Self::Diff,
        Self::Preview,
        Self::Build,
        Self::Terminal,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Search => "Search",
            Self::Editor => "Editor",
            Self::Diff => "Diff",
            Self::Preview => "Preview",
            Self::Build => "Build",
            Self::Terminal => "Terminal",
        }
    }

    /// Whether it's one of the four beside the files from `md` up.
    pub(crate) fn main(self) -> bool {
        matches!(
            self,
            Self::Editor | Self::Diff | Self::Preview | Self::Build
        )
    }

    /// Whether it's one of the two under the middle tab row at `lg`.
    pub(crate) fn page(self) -> bool {
        matches!(self, Self::Editor | Self::Preview)
    }
}

/// The panes a tab row lists at `bp`.
pub(crate) fn tabs_at(bp: Breakpoint) -> &'static [Pane] {
    match bp {
        Breakpoint::Xs | Breakpoint::Sm => &Pane::ALL,
        Breakpoint::Md => &[Pane::Editor, Pane::Diff, Pane::Preview, Pane::Build],
        _ => &[Pane::Editor, Pane::Preview],
    }
}

/// What's on screen, built by the caller.
pub(crate) struct Panes {
    pub(crate) bar: Element,
    pub(crate) tree: Element,
    pub(crate) search: Element,
    pub(crate) results: Element,
    pub(crate) editor: Element,
    pub(crate) diff: Element,
    pub(crate) preview: Element,
    pub(crate) log: Element,
    pub(crate) terminal: Element,
    pub(crate) keys: Element,
}

/// Which panes show: the width, and the panes picked last.
#[derive(Clone)]
pub(crate) struct View {
    pub(crate) bp: Breakpoint,
    /// The pane picked last.
    pub(crate) shown: Pane,
    /// The last of the editor, diff, preview and build log picked.
    pub(crate) main: Pane,
    /// The last of the editor and preview picked.
    pub(crate) page: Pane,
    /// Called with the pane a tab click picked.
    pub(crate) on_tab: Rc<dyn Fn(Pane)>,
}

impl View {
    /// A tab row for `bp`, with `selected` picked.
    fn nav(&self, selected: Pane) -> Nav {
        let tabs = tabs_at(self.bp);
        let at = tabs.iter().position(|p| *p == selected).unwrap_or(0);
        let on_tab = Rc::clone(&self.on_tab);
        Nav::new(tabs.iter().map(|p| p.label()))
            .selected(at)
            .style(TabStyle::Tabs)
            .on_change(move |i| {
                if let Some(pane) = tabs.get(i) {
                    on_tab(*pane);
                }
            })
    }
}

/// The whole screen.
pub(crate) fn screen(view: &View, panes: Panes) -> Element {
    let narrow = view.bp < Breakpoint::Md;
    let wide = view.bp >= Breakpoint::Lg;
    let shown = view.shown;
    // What shows beside the files when there's room for one pane only.
    let main = if narrow { shown } else { view.main };

    let left_on = !narrow || matches!(shown, Pane::Files | Pane::Search);
    let tree_on = !narrow || shown == Pane::Files;
    let search_on = !narrow || shown == Pane::Search;
    let left = rows([
        (panes.tree, Height::Weight(3), !tree_on),
        (panes.search, Height::Auto, !search_on),
        (panes.results, Height::Weight(2), !search_on),
    ]);

    // At lg the middle shows the editor or the preview, and the side the
    // diff and the build log. Narrower, one of the four shows.
    let page = if wide { view.page } else { main };
    let center = rows([
        (view.nav(page).into(), Height::Auto, narrow),
        (panes.editor, Height::Weight(1), page != Pane::Editor),
        (panes.preview, Height::Weight(1), page != Pane::Preview),
    ]);
    let side = rows([
        (view.nav(main).into(), Height::Auto, narrow || wide),
        (panes.diff, Height::Weight(3), !wide && main != Pane::Diff),
        (panes.log, Height::Weight(2), !wide && main != Pane::Build),
    ]);
    let center_on = wide || main.page();
    let side_on = wide || matches!(main, Pane::Diff | Pane::Build);
    let middle = Row::new()
        .fill()
        .child(Element::from(Col::new(12).lg(7).xl(6).child(center)).hidden(!center_on))
        .child(Element::from(Col::new(12).lg(5).xl(6).child(side)).hidden(!side_on));

    let body = Row::new()
        .fill()
        .child(Element::from(Col::new(12).md(4).lg(3).xl(2).child(left)).hidden(!left_on))
        .child(
            Element::from(Col::new(12).md(8).lg(9).xl(10).child(middle)).hidden(left_on && narrow),
        );

    // The terminal is never hidden, as a hidden Terminal is resized to
    // one column and the shell wraps what it printed to fit. Narrow, it's
    // squashed to no rows instead: its lines go to the scrollback and come
    // back. It's out of the grid's columns for that, as a hidden column
    // would hide it too.
    let terminal_only = narrow && shown == Pane::Terminal;
    let terminal = if narrow && !terminal_only {
        Height::Cells(0)
    } else {
        Height::Weight(1)
    };
    rows([
        (panes.bar, Height::Cells(1), false),
        (view.nav(shown).into(), Height::Auto, !narrow),
        (body.into(), Height::Weight(2), terminal_only),
        (panes.terminal, terminal, false),
        (panes.keys, Height::Cells(1), false),
    ])
}

/// How the last build went, for the bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Last {
    None,
    Running,
    Passed(f64),
    Failed,
}

/// The bar along the top: the folder, the branch and the last build.
pub(crate) fn bar(folder: &str, branch: Option<&str>, last: &Last) -> Element {
    let mut end = Row::new()
        .gutter(1, 0)
        .child(Col::auto().child(muted(folder)));
    if let Some(branch) = branch {
        let branch = Badge::new(format!("⎇ {branch}")).variant(Variant::Info);
        end = end.child(Col::auto().child(branch));
    }
    let build: Option<Element> = match last {
        Last::None => None,
        Last::Running => Some(Spinner::new().label("building").into()),
        Last::Passed(secs) => Some(
            Badge::new(format!("✓ built in {secs:.1}s"))
                .variant(Variant::Success)
                .into(),
        ),
        Last::Failed => Some(Badge::new("✗ build failed").variant(Variant::Danger).into()),
    };
    if let Some(build) = build {
        end = end.child(Col::auto().child(build));
    }
    Navbar::new().brand("coding").end(end).into()
}

/// The keys along the bottom, fewer as it narrows.
pub(crate) fn keys(bp: Breakpoint) -> Element {
    let text = match bp {
        Breakpoint::Xs => " Alt+1…7 panes · Alt+m build · Alt+n notes",
        Breakpoint::Sm | Breakpoint::Md => {
            " Alt+1…7 panes · Alt+m build · Alt+r refresh · Alt+n notifications · q quits in the tree"
        }
        _ => {
            " Alt+1…7 files, search, editor, diff, preview, build log, terminal · Alt+m build · Alt+r refresh · Alt+n notifications · q quits in the tree"
        }
    };
    muted(text)
}

/// A pane with nothing to show yet, saying why.
pub(crate) fn empty(title: &str, why: &str) -> Element {
    // Focusable, so focus sent here leaves the pane it was in.
    Card::new()
        .title(title)
        .child(muted(why))
        .focusable(true)
        .into()
}

fn muted(text: &str) -> Element {
    let colour = Theme::default().colour(Role::Muted);
    Text::new(text).style(Style::new().fg(colour)).into()
}

/// How tall a child of [`Rows`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Height {
    /// This many rows.
    Cells(u16),
    /// As tall as it measures.
    Auto,
    /// A share of what's left, by weight.
    Weight(u16),
}

/// Children one under another, each at its [`Height`]. A hidden child
/// takes no room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rows(pub Vec<Height>);

/// `children` in [`Rows`], each with its height and whether it's hidden.
pub(crate) fn rows(children: impl IntoIterator<Item = (Element, Height, bool)>) -> Element {
    let mut stack = Stack::new();
    let mut heights = Vec::new();
    for (child, height, hidden) in children {
        stack = stack.child(child.hidden(hidden));
        heights.push(height);
    }
    Element::from(stack).layout(Rows(heights))
}

impl Layout for Rows {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let n = children.len();
        let mut tall = vec![0u16; n];
        let mut left = area.height;
        let mut weights = 0u32;
        for (i, tall) in tall.iter_mut().enumerate() {
            if children.hidden(i) {
                continue;
            }
            match self.0.get(i).copied().unwrap_or(Height::Weight(1)) {
                Height::Cells(c) => *tall = c.min(left),
                Height::Auto => {
                    let limits = Limits {
                        min: Size::default(),
                        max: Size {
                            width: area.width,
                            height: left,
                        },
                    };
                    *tall = children.measure(i, limits).height.min(left);
                }
                Height::Weight(w) => weights += u32::from(w),
            }
            left -= *tall;
        }
        // What's left goes by weight, the rounding to the last one.
        let mut last = None;
        let mut given = 0u16;
        for (i, tall) in tall.iter_mut().enumerate() {
            if children.hidden(i) {
                continue;
            }
            if let Some(Height::Weight(w)) = self.0.get(i).copied() {
                let share = u32::from(left) * u32::from(w) / weights.max(1);
                *tall = u16::try_from(share).unwrap_or(left);
                given += *tall;
                last = Some(i);
            }
        }
        if let Some(i) = last {
            tall[i] += left.saturating_sub(given);
        }
        let mut y = area.y;
        for (i, h) in tall.into_iter().enumerate() {
            if children.hidden(i) {
                out.push(Rect::ZERO);
                continue;
            }
            out.push(Rect::new(area.x, y, area.width, h));
            y = y.saturating_add(h);
        }
    }
}
