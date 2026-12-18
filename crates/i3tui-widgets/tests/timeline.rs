//! The timeline's layout, cursor and wide cells.
use i3tui_tiles::Theme;
use i3tui_widgets::timeline::{Entry, Source, Timeline, TimelineView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;

fn source(name: &str, columns: &[&str], entries: Vec<Entry>) -> Source {
    Source {
        name: name.to_owned(),
        columns: columns.iter().map(|c| (*c).to_owned()).collect(),
        entries,
    }
}

fn cells(text: &[&str]) -> Vec<String> {
    text.iter().map(|t| (*t).to_owned()).collect()
}

#[test]
fn a_span_card_and_a_later_card_in_its_lane_never_overlap() {
    // A span from the 10th to the 13th, then moments on the 11th (a
    // second sub-lane) and the 12th (back in the first, under the span).
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source(
        "events",
        &["what"],
        vec![
            Entry::span("s", 10 * DAY, 13 * DAY, cells(&["Strike"])),
            Entry::at("a", 11 * DAY + 9 * HOUR, cells(&["Talks"])),
            Entry::at("b", 12 * DAY + 9 * HOUR, cells(&["Deal"])),
        ],
    )]);
    let layout = timeline.layout(Rect::new(0, 0, 80, 40));
    for (i, one) in layout.cards.iter().enumerate() {
        for two in &layout.cards[i + 1..] {
            assert!(
                one.area.intersection(two.area).is_empty(),
                "cards {} and {} overlap: {:?} and {:?}",
                one.card,
                two.card,
                one.area,
                two.area
            );
        }
    }
}

#[test]
fn a_new_zone_keeps_the_cursor_on_a_card() {
    // Two moments on two UTC days, the cursor on the second; two hours
    // east they are one local day, one card.
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source(
        "events",
        &["what"],
        vec![
            Entry::at("a", 10 * DAY + 23 * HOUR, cells(&["Late"])),
            Entry::at("b", 11 * DAY + HOUR, cells(&["Early"])),
        ],
    )]);
    assert!(timeline.next_card(true));
    assert_eq!(timeline.selected().map(|e| e.key.as_str()), Some("b"));
    timeline.set_offset(2 * HOUR);
    assert_eq!(timeline.cards().len(), 1);
    assert!(
        timeline.selected().is_some(),
        "the cursor on card {} of {}",
        timeline.card(),
        timeline.cards().len()
    );
}

#[test]
fn go_to_inside_a_span_puts_the_cursor_on_a_card_in_sight() {
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source(
        "events",
        &["what"],
        vec![
            Entry::span("s", 10 * DAY, 20 * DAY, cells(&["Strike"])),
            Entry::at("a", 25 * DAY, cells(&["Talks"])),
        ],
    )]);
    timeline.go_to(15 * DAY);
    let layout = timeline.layout(Rect::new(0, 0, 80, 30));
    assert!(
        layout
            .cards
            .iter()
            .any(|placed| placed.card == timeline.card()),
        "cursor on card {} ({:?}), drawn: {:?}",
        timeline.card(),
        timeline.selected().map(|e| &e.key),
        layout.cards
    );
}

#[test]
fn a_table_card_s_columns_line_up_with_wide_cells() {
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source(
        "people",
        &["name", "title"],
        vec![
            Entry::at("p", 10 * DAY, cells(&["日本語", "Minister"])),
            Entry::at("q", 10 * DAY, cells(&["Bo", "Director"])),
        ],
    )]);
    let theme = Theme::default();
    let area = Rect::new(0, 0, 80, 12);
    let mut buf = Buffer::empty(area);
    TimelineView::new(&timeline, &theme).render(area, &mut buf);
    // The column of the bar between the cells on each row.
    let bar_x = |needle: &str| -> Option<u16> {
        (0..area.height).find_map(|y| {
            let row: Vec<&str> = (0..area.width).map(|x| buf[(x, y)].symbol()).collect();
            let text: String = row.concat();
            text.contains(needle)
                .then(|| {
                    (13..area.width).find(|x| {
                        row[usize::from(*x)] == "│"
                            && row[..usize::from(*x)].concat().contains(needle)
                    })
                })
                .flatten()
        })
    };
    assert_eq!(
        bar_x("日"),
        bar_x("Bo"),
        "the bar between the columns lines up"
    );
}

#[test]
fn overlapping_cards_get_their_width_when_the_room_has_it() {
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source(
        "events",
        &["what"],
        vec![
            Entry::span("s", 10 * DAY, 14 * DAY, cells(&["Strike"])),
            Entry::at("a", 11 * DAY, cells(&["Port deal"])),
        ],
    )]);
    // 68 cells right of the gutter; the two cards want 8 and 11.
    let layout = timeline.layout(Rect::new(0, 0, 80, 30));
    let widths: Vec<u16> = layout
        .cards
        .iter()
        .map(|placed| placed.area.width)
        .collect();
    assert_eq!(widths, [8, 11], "{layout:?}");
}

#[test]
fn zooming_keeps_the_cursor_on_its_entry() {
    // Two sources on two days of one week; the cursor on the second
    // source's card. Zoomed out to weeks, its entry is still the one on.
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![
        source(
            "stories",
            &["title"],
            vec![Entry::at("a", 12 * DAY, cells(&["Port deal"]))],
        ),
        source(
            "events",
            &["what"],
            vec![Entry::at("b", 14 * DAY, cells(&["Strike"]))],
        ),
    ]);
    assert!(timeline.next_card(true));
    assert_eq!(timeline.selected().map(|e| e.key.as_str()), Some("b"));
    assert!(timeline.zoom(false));
    assert_eq!(timeline.selected().map(|e| e.key.as_str()), Some("b"));
}

#[test]
fn new_sources_keep_the_cursor_on_its_row_in_a_card() {
    let entries = || {
        vec![
            Entry::at("a", 12 * DAY, cells(&["one"])),
            Entry::at("b", 12 * DAY + HOUR, cells(&["two"])),
            Entry::at("c", 12 * DAY + 2 * HOUR, cells(&["three"])),
        ]
    };
    let mut timeline = Timeline::new();
    timeline.set_sources(vec![source("events", &["what"], entries())]);
    assert_eq!(timeline.cards().len(), 1);
    assert!(timeline.enter());
    assert!(timeline.step_row(true));
    assert_eq!(timeline.selected().map(|e| e.key.as_str()), Some("b"));
    timeline.set_sources(vec![source("events", &["what"], entries())]);
    assert_eq!(timeline.selected().map(|e| e.key.as_str()), Some("b"));
    assert_eq!(timeline.row(), Some(1));
}
