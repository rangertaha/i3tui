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
