//! A count before `G` goes to that row, as the help says.
mod host;

use std::cell::Cell;
use std::rc::Rc;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::list::{List, ListModel};
use i3tui_widgets::logview::{Level, Log, LogWidget};
use i3tui_widgets::textarea::{TextArea, TextAreaWidget};
use i3tui_widgets::textview::{Document, ReaderWidget};
use i3tui_widgets::tree::{Node, TreeSource, TreeWidget};

/// Presses `keys` in a pane of `widget`, then reads `at` off it.
fn after<W: i3tui_tiles::widget::Widget + 'static>(
    widget: W,
    keys: &str,
    at: fn(&mut W) -> usize,
) -> usize {
    let seen = Rc::new(Cell::new(usize::MAX));
    let kept = Rc::clone(&seen);
    let mut manager = host::host(widget, Some(Box::new(move |w: &mut W| kept.set(at(w)))));
    let _ = host::screen(&mut manager, 60, 20);
    host::press(&mut manager, "i");
    host::press(&mut manager, keys);
    seen.get()
}

fn rows(n: usize) -> Vec<(String, Vec<String>)> {
    (1..=n)
        .map(|row| (row.to_string(), vec![format!("row {row}")]))
        .collect()
}

#[test]
fn five_g_in_a_list_goes_to_its_fifth_row() {
    let mut model = ListModel::new(vec!["Name".to_owned()]);
    model.set_rows(rows(30));
    let widget: List<NoApp> = List::new(model, Theme::default());
    let at = |w: &mut List<NoApp>| {
        w.model()
            .selected()
            .and_then(|row| row.key.parse().ok())
            .unwrap_or(0)
    };
    assert_eq!(after(widget, "5 G", at), 5);
}

#[test]
fn a_count_past_the_end_goes_to_the_last_row() {
    let mut model = ListModel::new(vec!["Name".to_owned()]);
    model.set_rows(rows(30));
    let widget: List<NoApp> = List::new(model, Theme::default());
    let at = |w: &mut List<NoApp>| {
        w.model()
            .selected()
            .and_then(|row| row.key.parse().ok())
            .unwrap_or(0)
    };
    assert_eq!(after(widget, "9 9 G", at), 30);
}

struct Flat;

impl TreeSource for Flat {
    fn children(&self, path: &[String]) -> Vec<Node> {
        if !path.is_empty() {
            return Vec::new();
        }
        (0..30)
            .map(|n| Node::new(&n.to_string(), &format!("node {n}"), false))
            .collect()
    }
}

#[test]
fn five_g_in_a_tree_goes_to_its_fifth_row() {
    let widget: TreeWidget<Flat, NoApp> = TreeWidget::new(Flat, Theme::default());
    let at = |w: &mut TreeWidget<Flat, NoApp>| w.tree().cursor();
    assert_eq!(after(widget, "5 G", at), 4);
}

#[test]
fn five_g_in_a_log_goes_to_its_fifth_line() {
    let mut log = Log::new(100);
    for n in 0..30 {
        log.push(Level::Info, &format!("line {n}"));
    }
    let widget: LogWidget<NoApp> = LogWidget::new(log, Theme::default());
    let at = |w: &mut LogWidget<NoApp>| w.log().cursor();
    assert_eq!(after(widget, "5 G", at), 4);
}

#[test]
fn five_g_in_a_reader_puts_its_fifth_line_on_top() {
    let text: Vec<String> = (0..60).map(|n| format!("line {n}")).collect();
    let widget: ReaderWidget<NoApp> =
        ReaderWidget::new(Document::plain(&text.join("\n")), Theme::default());
    let at = |w: &mut ReaderWidget<NoApp>| w.reader_mut().top();
    assert_eq!(after(widget, "5 G", at), 4);
}

#[test]
fn five_g_in_a_text_area_goes_to_its_fifth_line() {
    let text: Vec<String> = (0..30).map(|n| format!("line {n}")).collect();
    let widget: TextAreaWidget<NoApp> =
        TextAreaWidget::new(TextArea::new(&text.join("\n")), Theme::default());
    let at = |w: &mut TextAreaWidget<NoApp>| w.text().cursor().0;
    assert_eq!(after(widget, "5 G", at), 4);
}

#[test]
fn five_gg_in_a_text_area_goes_to_its_fifth_line() {
    let text: Vec<String> = (0..30).map(|n| format!("line {n}")).collect();
    let widget: TextAreaWidget<NoApp> =
        TextAreaWidget::new(TextArea::new(&text.join("\n")), Theme::default());
    let at = |w: &mut TextAreaWidget<NoApp>| w.text().cursor().0;
    assert_eq!(after(widget, "G 5 g g", at), 4);
}

#[test]
fn a_count_before_p_in_a_text_area_puts_that_many() {
    let widget: TextAreaWidget<NoApp> = TextAreaWidget::new(TextArea::new("a"), Theme::default());
    let at = |w: &mut TextAreaWidget<NoApp>| w.text().line_count();
    assert_eq!(after(widget, "y y 3 p", at), 4);
}
