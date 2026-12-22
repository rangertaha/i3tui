//! `--tui`: the blocks as a one-row status line in the terminal, drawn
//! by the `StatusLine` component, each piece a segment at the right as
//! i3bar sets them. A click on one goes to its block as i3bar's would.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_app::{App, Builder};
use i3tui_components::{Segment, StatusLine, Tint};
use i3tui_kernel::{Cx, Element, Handled, MouseButton, MouseEvent, MouseKind, component};
use i3tui_layout::{Col, Row as GridRow};
use i3tui_runtime::Runtime;
use i3tui_text::cells;
use i3tui_theme::{Theme, Variant};

use crate::block::{Click, Shown, Tone};
use crate::engine::{Engine, Handle, Row};

/// The app that shows `engine`'s blocks in `theme`, its scripts in
/// `runtime`, stopped as it ends.
#[must_use]
pub fn app(engine: Engine, theme: &Theme, runtime: Runtime) -> Builder {
    let props = Props {
        handle: engine.handle(),
        engine: Rc::new(RefCell::new(Some(engine))),
    };
    App::builder()
        .root(component(view, props))
        .name("i3tui-status")
        .theme(theme.name())
        .runtime(runtime)
}

#[derive(Clone)]
struct Props {
    /// Taken once, as the view mounts, and run on a thread of its own.
    engine: Rc<RefCell<Option<Engine>>>,
    handle: Handle,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.engine, &other.engine)
    }
}

/// A line the engine wrote, posted to the view.
struct Posted(Vec<Row>);

/// A piece as the line places it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// Its block's name.
    pub name: String,
    /// Its instance.
    pub instance: Option<String>,
    /// What it shows, a space either side.
    pub text: String,
    /// Its colour.
    pub tint: Tint,
    /// A separator after it.
    pub separator: bool,
    /// Its first column.
    pub x: u16,
    /// Its width in cells, the separator's in.
    pub width: u16,
}

/// The tint a piece is drawn in.
#[must_use]
pub fn tint(shown: &Shown) -> Tint {
    if shown.urgent {
        return Tint::Block(Variant::Danger);
    }
    match shown.tone {
        Tone::Plain => Tint::Text,
        Tone::Good => Tint::Ink(Variant::Success),
        Tone::Warning => Tint::Ink(Variant::Warning),
        Tone::Danger => Tint::Ink(Variant::Danger),
        Tone::Focused => Tint::Block(Variant::Primary),
        Tone::Muted => Tint::Plain,
    }
}

/// Where each piece of `rows` goes on a line `width` cells wide: at the
/// right, in order. Short texts stand in when the full ones don't fit,
/// and the first pieces give way when even those don't, as `StatusLine`
/// draws it.
#[must_use]
pub fn place(rows: &[Row], width: u16) -> Vec<Placed> {
    let lay = |short: bool| -> Vec<Placed> {
        let mut out = Vec::new();
        for row in rows {
            let last = row.shown.len().saturating_sub(1);
            for (at, shown) in row.shown.iter().enumerate() {
                let words = match (&shown.short, short) {
                    (Some(text), true) => text,
                    _ => &shown.text,
                };
                let text = format!(" {} ", words.replace(char::is_control, " "));
                let separator = row.separator && at == last;
                let wide = cells::width(&text).count() + usize::from(separator);
                out.push(Placed {
                    name: row.name.clone(),
                    instance: shown.instance.clone(),
                    text,
                    tint: tint(shown),
                    separator,
                    x: 0,
                    width: u16::try_from(wide).unwrap_or(u16::MAX),
                });
            }
        }
        // No separator after the last.
        if let Some(last) = out.last_mut().filter(|last| last.separator) {
            last.separator = false;
            last.width = last.width.saturating_sub(1);
        }
        out
    };
    let total = |pieces: &[Placed]| pieces.iter().map(|p| u32::from(p.width)).sum::<u32>();
    let mut pieces = lay(false);
    if total(&pieces) > u32::from(width) {
        pieces = lay(true);
    }
    let mut skip = 0;
    while skip < pieces.len() && total(&pieces[skip..]) > u32::from(width) {
        skip += 1;
    }
    let mut pieces = pieces.split_off(skip);
    let mut x = u32::from(width).saturating_sub(total(&pieces));
    for piece in &mut pieces {
        piece.x = u16::try_from(x).unwrap_or(u16::MAX);
        x += u32::from(piece.width);
    }
    pieces
}

/// The piece at column `x`.
#[must_use]
pub fn at(pieces: &[Placed], x: u16) -> Option<&Placed> {
    pieces
        .iter()
        .find(|piece| x >= piece.x && x < piece.x.saturating_add(piece.width))
}

/// i3bar's button for a mouse event: 1 left, 2 middle, 3 right, 4 and 5
/// the wheel; none for a move or a release.
#[must_use]
pub fn button(event: &MouseEvent) -> Option<u32> {
    match event.kind {
        MouseKind::Down => Some(match event.button {
            MouseButton::Left => 1,
            MouseButton::Middle => 2,
            MouseButton::Right => 3,
        }),
        MouseKind::ScrollUp => Some(4),
        MouseKind::ScrollDown => Some(5),
        _ => None,
    }
}

fn view(cx: &mut Cx, p: &Props) -> Element {
    let sender = cx.sender();
    let rows = cx.use_ref(Vec::<Row>::new);
    if let Some(Posted(line)) = cx.use_posted::<Posted>() {
        *rows.borrow_mut() = line;
    }
    let (engine, handle) = (Rc::clone(&p.engine), p.handle.clone());
    cx.use_effect((), move |()| {
        if let Some(engine) = engine.borrow_mut().take() {
            std::thread::spawn(move || {
                engine.run(|rows| {
                    sender.post(Box::new(Posted(rows.to_vec())));
                    Ok(())
                })
            });
        }
        move || handle.end()
    });
    let width = cx.use_area().width;
    let pieces = place(&rows.borrow(), width);
    let mut line = StatusLine::new();
    for piece in &pieces {
        let mut segment = Segment::new().add(piece.text.clone(), piece.tint);
        if piece.separator {
            segment = segment.add("│", Tint::Plain);
        }
        line = line.right(segment);
    }
    let handle = p.handle.clone();
    let line = Element::from(line).on_mouse(move |event| {
        let (Some(button), Some((x, y))) = (button(event), event.local()) else {
            return Handled::No;
        };
        let Some(piece) = at(&pieces, x) else {
            return Handled::No;
        };
        handle.click(Click {
            name: piece.name.clone(),
            instance: piece.instance.clone(),
            button,
            x: i64::from(event.x),
            y: i64::from(y),
        });
        Handled::Yes
    });
    GridRow::new().child(Col::new(12).child(line)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, texts: &[(&str, Option<&str>)]) -> Row {
        Row {
            name: name.to_owned(),
            separator: true,
            min_width: None,
            shown: texts
                .iter()
                .map(|(text, short)| Shown::new(*text).short(short.map(str::to_owned)))
                .collect(),
        }
    }

    #[test]
    fn pieces_sit_at_the_right_with_separators_between() {
        let rows = [
            row("cpu", &[("CPU 3%", None)]),
            row("time", &[("12:00", None)]),
        ];
        let pieces = place(&rows, 30);
        // " CPU 3% │" is 9, " 12:00 " is 7: 16 in all, from 14.
        assert_eq!(pieces[0].x, 14);
        assert_eq!(pieces[0].width, 9);
        assert!(pieces[0].separator);
        assert_eq!(pieces[1].x, 23);
        assert!(!pieces[1].separator);
        assert_eq!(at(&pieces, 14).map(|p| p.name.as_str()), Some("cpu"));
        assert_eq!(at(&pieces, 25).map(|p| p.name.as_str()), Some("time"));
        assert_eq!(at(&pieces, 5), None);
    }

    #[test]
    fn short_texts_stand_in_then_the_first_give_way() {
        let rows = [
            row("cpu", &[("CPU 3%", Some("3%"))]),
            row("time", &[("2026-12-22 12:00", Some("12:00"))]),
        ];
        let full = place(&rows, 40);
        assert_eq!(full[1].text, " 2026-12-22 12:00 ");
        let short = place(&rows, 12);
        assert_eq!(short[0].text, " 3% ");
        assert_eq!(short[1].text, " 12:00 ");
        let narrow = place(&rows, 8);
        assert_eq!(narrow.len(), 1);
        assert_eq!(narrow[0].name, "time");
    }

    #[test]
    fn tones_take_the_theme_s_variants() {
        assert_eq!(tint(&Shown::new("a")), Tint::Text);
        assert_eq!(
            tint(&Shown::new("a").tone(Tone::Warning)),
            Tint::Ink(Variant::Warning)
        );
        let urgent = Shown {
            urgent: true,
            ..Shown::new("a")
        };
        assert_eq!(tint(&urgent), Tint::Block(Variant::Danger));
    }
}
