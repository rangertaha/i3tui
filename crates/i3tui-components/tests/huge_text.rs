//! Text far wider than any screen, in every component that shows text.
//! Widths added up in cells never overflow, so nothing fails to draw.
#![allow(clippy::unwrap_used, clippy::too_many_lines, reason = "tests")]
use i3tui_components::{
    Accordion, Alert, Answer, Badge, Breadcrumb, Button, Card, Column, Dialog, Diff, Editor, Feed,
    Input, Inspector, Kbd, List, LogView, Navbar, Progress, Select, Span, StreamTable, Tabs,
    TagInput, Textarea, TickerTape, Timeline, Toasts,
};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, KeyCode};
use serde_json::json;

#[test]
fn every_component_draws_text_wider_than_a_u16_adds_up_to() {
    let huge = format!("a {}", "x".repeat(70_000));
    let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
        .unwrap()
        .and_hms_opt(10, 0, 0)
        .unwrap();
    let els: Vec<(&str, Element)> = vec![
        ("select", Select::new(vec![huge.clone(), "b".into()]).into()),
        (
            "timeline",
            Timeline::new([
                Span::new(&huge, at, at + chrono::TimeDelta::hours(2)).note(huge.clone())
            ])
            .into(),
        ),
        (
            "tabs",
            Tabs::new().tab(&huge, i3tui_kernel::Text::new("x")).into(),
        ),
        (
            "table",
            StreamTable::new([Column::new(&huge)])
                .rows([json!({"key": "a", &huge: huge.clone()})])
                .into(),
        ),
        (
            "list",
            List::feed(Feed::rows([json!({"key": "a", "t": huge.clone()})]))
                .title(&huge)
                .into(),
        ),
        (
            "card",
            Card::new()
                .title(&huge)
                .subtitle(&huge)
                .child(i3tui_kernel::Text::new("x"))
                .into(),
        ),
        ("alert", Alert::new(&huge).into()),
        ("badge", Badge::new(&huge).into()),
        ("button", Button::new(&huge).into()),
        (
            "progress",
            Progress::new(0.5).label(&huge).detail(&huge).into(),
        ),
        ("input", Input::new(&huge).placeholder(&huge).into()),
        ("textarea", Textarea::new(&huge).into()),
        (
            "breadcrumb",
            Breadcrumb::new([huge.clone(), huge.clone()]).into(),
        ),
        (
            "navbar",
            Navbar::new().brand(&huge).link(&huge, true, || {}).into(),
        ),
        ("tag", TagInput::new([huge.clone()]).into()),
        (
            "toast",
            Toasts::new(i3tui_kernel::Text::new(huge.clone())).into(),
        ),
        ("kbd", Kbd::new(&huge).into()),
        (
            "modal",
            Dialog::new(huge.clone())
                .title(&huge)
                .open(true)
                .button(&huge, Answer::Yes)
                .into(),
        ),
        ("logview", LogView::new([huge.clone()]).into()),
        (
            "inspector",
            Inspector::new(json!({ huge.clone(): huge.clone() })).into(),
        ),
        (
            "diff",
            Diff::strings(huge.clone(), format!("{huge}y")).into(),
        ),
        ("editor", Editor::new(&huge).into()),
        (
            "ticker",
            TickerTape::quotes(Feed::rows([
                json!({"key": "a", "symbol": huge.clone(), "last": 1.0}),
            ]))
            .into(),
        ),
        (
            "accordion",
            Accordion::new()
                .item(&huge, i3tui_kernel::Text::new("x"))
                .into(),
        ),
    ];
    for (name, el) in els {
        let mut t = TestApp::new(el).size(60, 12);
        t.frame();
        t.press(KeyCode::Tab);
        t.press(KeyCode::Char('l'));
        t.press(KeyCode::End);
        t.frame();
        // What the kernel draws in place of a part that panicked.
        assert!(!t.screen().contains("ERROR"), "{name}:\n{}", t.screen());
    }
}
