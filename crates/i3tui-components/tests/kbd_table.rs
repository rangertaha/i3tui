//! Key caps in a table, as the docs' shortcuts picture draws them: one
//! row a line, the caps to the right of what they do.

use i3tui_components::{Card, Kbd};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Text};
use i3tui_layout::{Col, Row};

const ROWS: [(&str, &str); 5] = [
    ("Save the file", "Ctrl+s"),
    ("Split right", "$mod+b"),
    ("Go to the top", "g g"),
    ("Open the picker", "$mod+Space Space"),
    ("Quit", ": q Enter"),
];

/// What each row's caps read as on screen, with the default `$mod`.
const CAPS: [&str; 5] = [
    "Ctrl  +  s",
    "Alt  +  b",
    "g    g",
    "Alt  +  Space    Space",
    ":    q    ⏎",
];

fn screen(card: Card) -> Vec<String> {
    // The docs picture's size.
    let mut app = TestApp::new(card.into()).size(72, 8);
    app.frame();
    app.screen().lines().map(str::to_owned).collect()
}

/// Checks each row sits on its own line, inside the card's border, with
/// its caps after its label and `spelled` after the caps when given.
fn one_row_a_line(lines: &[String], spelled: bool) {
    let shown = lines.join("\n");
    for (n, ((does, keys), caps)) in ROWS.iter().zip(CAPS).enumerate() {
        let line = &lines[n + 1];
        let label = line.find(does);
        let cap = line.find(caps);
        assert!(
            label.is_some() && cap > label,
            "row {n} isn't `{does}` then `{caps}` on one line:\n{shown}"
        );
        if spelled {
            assert!(
                line.rfind(keys) > cap,
                "row {n} has no `{keys}` after its caps:\n{shown}"
            );
        }
    }
    let below = lines[6].trim_matches(|c| c == '│' || c == ' ');
    assert!(
        below.is_empty(),
        "nothing wraps past the five rows:\n{shown}"
    );
}

#[test]
fn a_table_of_spans_keeps_one_row_a_line() {
    let mut card = Card::new().title("shortcuts");
    for (does, keys) in ROWS {
        card = card.child(
            Row::new()
                .gutter(1, 0)
                .child(Col::new(4).child(Text::new(does)))
                .child(Col::new(5).child(Kbd::new(keys)))
                .child(Col::new(3).child(Text::new(keys))),
        );
    }
    let lines = screen(card);
    one_row_a_line(&lines, true);
    // The caps line up in one column.
    let at: Vec<_> = CAPS
        .iter()
        .enumerate()
        .map(|(n, caps)| lines[n + 1].find(caps))
        .collect();
    assert!(at.windows(2).all(|w| w[0] == w[1]), "{}", lines.join("\n"));
}

#[test]
fn caps_in_a_row_of_their_own_leave_the_line_for_what_follows() {
    // A row of auto columns measures as wide as them, so the spelling
    // after it stays on the same line.
    let mut card = Card::new().title("shortcuts");
    for (does, keys) in ROWS {
        let caps: Element = Row::new().child(Col::auto().child(Kbd::new(keys))).into();
        card = card.child(
            Row::new()
                .gutter(1, 0)
                .child(Col::auto().child(Text::new(format!("{does:<16}"))))
                .child(Col::auto().child(caps))
                .child(Col::auto().child(Text::new(keys))),
        );
    }
    one_row_a_line(&screen(card), true);
}
