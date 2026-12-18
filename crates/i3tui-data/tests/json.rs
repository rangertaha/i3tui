//! JSON text read as times only when it is a date or a moment.

use i3tui_data::cell::{Cell, Kind};
use i3tui_data::json::cell_of;
use serde_json::json;

#[test]
fn text_only_like_a_date_stays_text() {
    for text in ["1-2-3", "12-05-2", "2024-1-5", "+2024-01-05", "99-12-31"] {
        assert_eq!(cell_of(&json!(text)), Cell::text(text), "{text}");
    }
    assert_eq!(cell_of(&json!("2024-01-05")).kind(), Kind::Time);
}
