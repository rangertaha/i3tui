//! Each component's page lists the actions its keys can be remapped by,
//! as its `KEYS` has them: the action, its keys, what it does, and the
//! `[keys.<kind>]` table that remaps them. `UPDATE_DOCS=1` writes the
//! tables in.

// Places in a page are byte offsets, found and cut by `str` itself.
#![allow(clippy::disallowed_methods)]

use i3tui_components::{
    Accordion, Alert, Answer, Autocomplete, Breadcrumb, Button, ButtonGroup, Calendar, Candles,
    Card, Chart, Check, DataTable, DatePicker, Dialog, Diff, Drawer, Editor, FailedUnits,
    FileBrowser, FileViewer, Form, Graph, Heatmap, History, Input, Inspector, Kanban, Ladder, Link,
    List, LogView, Markdown, Menu, Modal, Nav, Navbar, OrderTicket, Pagination, Popover, Qr, Radio,
    Range, Select, SourceBadge, Stepper, StreamTable, Switch, Tabs, TagInput, Terminal, Textarea,
    TickerTape, Timeline, Timer, Tooltip, Tree, Treemap, Windows, Workspaces,
};
use std::fmt::Write as _;

use i3tui_kernel::KeyAction;

/// Each component with keys: its page, from docs/, its name, the kind
/// its keys are remapped under, and its actions.
type Entry = (
    &'static str,
    &'static str,
    &'static str,
    &'static [KeyAction],
);

const COMPONENTS: &[Entry] = &[
    (
        "components/accordion.md",
        "Accordion",
        "accordion",
        Accordion::KEYS,
    ),
    ("components/alert.md", "Alert", "alert", Alert::KEYS),
    (
        "components/breadcrumb.md",
        "Breadcrumb",
        "breadcrumb",
        Breadcrumb::KEYS,
    ),
    ("components/buttons.md", "Button", "button", Button::KEYS),
    (
        "components/buttons.md",
        "ButtonGroup",
        "buttongroup",
        ButtonGroup::KEYS,
    ),
    (
        "components/calendar.md",
        "Calendar",
        "calendar",
        Calendar::KEYS,
    ),
    ("components/candles.md", "Candles", "candles", Candles::KEYS),
    ("components/card.md", "Card", "card", Card::KEYS),
    ("components/chart.md", "Chart", "chart", Chart::KEYS),
    (
        "components/data-table.md",
        "DataTable",
        "datatable",
        DataTable::KEYS,
    ),
    ("components/diff.md", "Diff", "diff", Diff::KEYS),
    ("components/drawer.md", "Drawer", "drawer", Drawer::KEYS),
    ("components/modal.md", "Modal", "modal", Modal::KEYS),
    (
        "components/dialog.md",
        "Dialog",
        "dialog",
        Dialog::<Answer>::KEYS,
    ),
    ("components/editor.md", "Editor", "editor", Editor::KEYS),
    (
        "components/failed-units.md",
        "FailedUnits",
        "failedunits",
        FailedUnits::KEYS,
    ),
    (
        "components/file-browser.md",
        "FileBrowser",
        "filebrowser",
        FileBrowser::KEYS,
    ),
    (
        "components/file-viewer.md",
        "FileViewer",
        "fileviewer",
        FileViewer::KEYS,
    ),
    ("components/graph.md", "Graph", "graph", Graph::KEYS),
    ("components/heatmap.md", "Heatmap", "heatmap", Heatmap::KEYS),
    ("components/history.md", "History", "history", History::KEYS),
    (
        "components/inspector.md",
        "Inspector",
        "inspector",
        Inspector::KEYS,
    ),
    ("components/kanban.md", "Kanban", "kanban", Kanban::KEYS),
    ("components/ladder.md", "Ladder", "ladder", Ladder::KEYS),
    ("components/list.md", "List", "list", List::KEYS),
    ("components/link.md", "Link", "link", Link::KEYS),
    (
        "components/log-view.md",
        "LogView",
        "logview",
        LogView::KEYS,
    ),
    (
        "components/markdown.md",
        "Markdown",
        "markdown",
        Markdown::KEYS,
    ),
    ("components/menu.md", "Menu", "menu", Menu::KEYS),
    // Mode takes no keys of its own: Tab lands on its source badge.
    (
        "components/mode.md",
        "SourceBadge",
        "sourcebadge",
        SourceBadge::KEYS,
    ),
    ("components/navbar.md", "Navbar", "navbar", Navbar::KEYS),
    ("components/nav-tabs.md", "Nav", "nav", Nav::KEYS),
    ("components/nav-tabs.md", "Tabs", "tabs", Tabs::KEYS),
    (
        "components/order-ticket.md",
        "OrderTicket",
        "orderticket",
        OrderTicket::KEYS,
    ),
    (
        "components/pagination.md",
        "Pagination",
        "pagination",
        Pagination::KEYS,
    ),
    ("components/qr-code.md", "Qr", "qr", Qr::KEYS),
    (
        "components/source-badge.md",
        "SourceBadge",
        "sourcebadge",
        SourceBadge::KEYS,
    ),
    (
        "components/table.md",
        "StreamTable",
        "streamtable",
        StreamTable::KEYS,
    ),
    (
        "components/terminal.md",
        "Terminal",
        "terminal",
        Terminal::KEYS,
    ),
    (
        "components/ticker-tape.md",
        "TickerTape",
        "tickertape",
        TickerTape::KEYS,
    ),
    (
        "components/timeline.md",
        "Timeline",
        "timeline",
        Timeline::KEYS,
    ),
    ("components/timer.md", "Timer", "timer", Timer::KEYS),
    ("components/tooltip.md", "Tooltip", "tooltip", Tooltip::KEYS),
    ("components/tooltip.md", "Popover", "popover", Popover::KEYS),
    ("components/tree.md", "Tree", "tree", Tree::<String>::KEYS),
    ("components/treemap.md", "Treemap", "treemap", Treemap::KEYS),
    // A List, so its keys remap under the List's kind.
    ("components/windows.md", "Windows", "list", Windows::KEYS),
    (
        "components/workspaces.md",
        "Workspaces",
        "workspaces",
        Workspaces::KEYS,
    ),
    (
        "forms/autocomplete.md",
        "Autocomplete",
        "autocomplete",
        Autocomplete::KEYS,
    ),
    ("forms/check.md", "Check", "check", Check::KEYS),
    ("forms/check.md", "Switch", "switch", Switch::KEYS),
    ("forms/check.md", "Radio", "radio", Radio::KEYS),
    (
        "forms/date-picker.md",
        "DatePicker",
        "datepicker",
        DatePicker::KEYS,
    ),
    ("forms/form.md", "Form", "form", Form::<()>::KEYS),
    ("forms/input.md", "Input", "input", Input::KEYS),
    ("forms/range.md", "Range", "range", Range::KEYS),
    ("forms/select.md", "Select", "select", Select::KEYS),
    ("forms/stepper.md", "Stepper", "stepper", Stepper::KEYS),
    ("forms/tag-input.md", "TagInput", "taginput", TagInput::KEYS),
    ("forms/textarea.md", "Textarea", "textarea", Textarea::KEYS),
];

/// The table a page holds for `name`, between its marks.
fn block(name: &str, kind: &str, keys: &[KeyAction]) -> String {
    let mut out = format!(
        "<!-- actions: {name} -->\n`{name}`'s actions, remapped in `[keys.{kind}]` \
         (see [Keys](../customize/app-config.md#keys)):\n\n| action | keys | does |\n|---|---|---|\n"
    );
    for action in keys {
        let keys: Vec<String> = action.keys.iter().map(|key| format!("`{key}`")).collect();
        let _ = writeln!(
            out,
            "| `{}` | {} | {} |",
            action.action,
            keys.join(", "),
            action.does
        );
    }
    out.push_str("<!-- /actions -->\n");
    out
}

/// Where a new table goes: the end of the page's Keys section, else
/// before its Accessibility or Made from section, else its end.
fn place(page: &str) -> usize {
    let next_after = |from: usize| {
        page[from..]
            .find("\n## ")
            .map_or(page.len(), |at| from + at + 1)
    };
    if let Some(keys) = page.find("\n## Keys\n") {
        return next_after(keys + 1);
    }
    ["\n## Accessibility\n", "\n## Made from\n"]
        .iter()
        .find_map(|heading| page.find(heading).map(|at| at + 1))
        .unwrap_or(page.len())
}

#[test]
fn every_component_s_page_lists_its_actions_as_its_keys_has_them() {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/");
    let update = std::env::var_os("UPDATE_DOCS").is_some();
    let mut wrong = Vec::new();
    for &(path, name, kind, keys) in COMPONENTS {
        let file = format!("{docs}{path}");
        let Ok(page) = std::fs::read_to_string(&file) else {
            wrong.push(format!("{path}: no page"));
            continue;
        };
        let want = block(name, kind, keys);
        let open = format!("<!-- actions: {name} -->\n");
        let have = page.find(&open).and_then(|at| {
            let end = page[at..].find("<!-- /actions -->\n")? + at + "<!-- /actions -->\n".len();
            Some((at, end))
        });
        let fixed = match have {
            Some((at, end)) if page[at..end] == want => continue,
            Some((at, end)) => format!("{}{want}{}", &page[..at], &page[end..]),
            None => {
                let at = place(&page);
                let gap = if page[..at].ends_with("\n\n") {
                    ""
                } else {
                    "\n"
                };
                format!("{}{gap}{want}\n{}", &page[..at], &page[at..])
            }
        };
        if update {
            if let Err(e) = std::fs::write(&file, fixed) {
                wrong.push(format!("{path}: {e}"));
            }
        } else {
            wrong.push(format!("{path}: {name}'s actions not as its KEYS has them"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{}\n(UPDATE_DOCS=1 writes the tables in)",
        wrong.join("\n")
    );
}
