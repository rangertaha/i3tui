//! Tooltip and popover: a small panel next to what it's about. See
//! docs/components/tooltip.md.
//!
//! Both float in the nearest [`Layers`](crate::Layers); with none above
//! they don't show.

use std::time::Duration;

use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Slot, common_options};
use crate::layer::Placement;
use i3tui_kernel::KeyAction;

/// A line or two about what the pointer rests on or what has focus.
/// Give it to a target with [`WithTooltip::tooltip`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    text: String,
    hint: Option<String>,
    title: Option<String>,
    shortcut: Option<String>,
    placement: Placement,
    delay: Duration,
    on_focus: bool,
    max_width: u16,
}

impl Tooltip {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new("close", &["Esc"], "hide it")];

    /// A tooltip whose first line is `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            hint: None,
            title: None,
            shortcut: None,
            placement: Placement::Below,
            delay: Duration::from_millis(500),
            on_focus: true,
            max_width: 40,
        }
    }

    /// A second, muted line.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// A bold title above the text.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A key at the right, like `Del`.
    #[must_use]
    pub fn shortcut(mut self, key: &str) -> Self {
        self.shortcut = Some(key.to_owned());
        self
    }

    /// The side to try first. `Below` by default.
    #[must_use]
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// How long the pointer rests before it shows. 500 ms by default.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Also shows while the target has focus. On by default.
    #[must_use]
    pub fn on_focus(mut self, on: bool) -> Self {
        self.on_focus = on;
        self
    }

    /// Columns of text before it wraps. 40 by default.
    #[must_use]
    pub fn max_width(mut self, cells: u16) -> Self {
        self.max_width = cells;
        self
    }
}

/// `.tooltip()` on anything that turns into an element.
pub trait WithTooltip: Into<Element> {
    /// This, with `tip` shown next to it.
    fn tooltip(self, tip: Tooltip) -> Element {
        element(
            imp::Tooltip,
            TipProps {
                target: Slot::new(vec![self.into()]),
                tip,
            },
        )
    }
}

impl<T: Into<Element>> WithTooltip for T {}

#[derive(Clone, PartialEq)]
struct TipProps {
    target: Slot,
    tip: Tooltip,
}

/// What opens a popover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Opens {
    /// A click on the trigger, or `Enter` or `Space` on it.
    #[default]
    Click,
    /// The pointer resting on the trigger.
    Hover,
    /// This key while the trigger has focus.
    Key(char),
}

/// Why a popover or a modal closed, or was asked to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloseReason {
    /// `Esc`.
    Esc,
    /// A click outside it.
    Outside,
    /// The trigger again.
    Trigger,
    /// Your code, through `.open(false)`.
    Code,
}

/// A panel you open from a trigger, holding any element. Focus stays in
/// it until it closes, then goes back to the trigger.
#[derive(Clone)]
pub struct Popover {
    props: PopProps,
    trigger: Option<Element>,
    content: Option<Element>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct PopProps {
    title: String,
    trigger: Slot,
    content: Slot,
    opens_on: Opens,
    placement: Placement,
    variant: Option<Variant>,
    open: Option<bool>,
    dismiss_on_outside: bool,
    on_open: Option<Callback<()>>,
    on_close: Option<Callback<CloseReason>>,
}

impl Popover {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new(
            "open",
            &["Enter", "Space"],
            "open or close it, when it opens on a click",
        ),
        KeyAction::new("close", &["Esc"], "close it"),
    ];

    /// A closed popover titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            props: PopProps {
                title: title.into(),
                trigger: Slot::default(),
                content: Slot::default(),
                opens_on: Opens::Click,
                placement: Placement::Below,
                variant: None,
                open: None,
                dismiss_on_outside: true,
                on_open: None,
                on_close: None,
            },
            trigger: None,
            content: None,
            common: Common::default(),
        }
    }

    /// What opens it, drawn in its place.
    #[must_use]
    pub fn trigger(mut self, trigger: impl Into<Element>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }

    /// What it holds.
    #[must_use]
    pub fn content(mut self, content: impl Into<Element>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// What opens it. `Click` by default.
    #[must_use]
    pub fn opens_on(mut self, opens: Opens) -> Self {
        self.props.opens_on = opens;
        self
    }

    /// The side to try first. `Below` by default.
    #[must_use]
    pub fn placement(mut self, placement: Placement) -> Self {
        self.props.placement = placement;
        self
    }

    /// The edge's colour, with the variant's word in the title.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    /// Opens or closes it from your own state.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.props.open = Some(open);
        self
    }

    /// A click outside closes it. On by default.
    #[must_use]
    pub fn dismiss_on_outside(mut self, dismiss: bool) -> Self {
        self.props.dismiss_on_outside = dismiss;
        self
    }

    /// Called when it opens.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_open = Some(Callback::new(move |()| f()));
        self
    }

    /// Called with why it closed.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn(CloseReason) + 'static) -> Self {
        self.props.on_close = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Popover> for Element {
    fn from(mut pop: Popover) -> Self {
        pop.props.trigger = Slot::new(pop.trigger.into_iter().collect());
        pop.props.content = Slot::new(pop.content.into_iter().collect());
        pop.common.apply(element(imp::Popover, pop.props))
    }
}

mod imp {
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind,
        PartId, Stack, State,
    };
    use i3tui_layout::Breakpoint;
    use ratatui_core::layout::{Position, Rect};

    use super::{CloseReason, Opens, PopProps, TipProps};
    use crate::base::{Column, Flow, Grow, Para, Skin, Strip, bold, fire, is_char, is_press};
    use crate::layer::{Anchor, Floating, INSET, Place, Want, Z, panel, use_layer};

    /// The target a tip or a popover opens beside.
    const TARGET: PartId = PartId::named("target");

    /// Whether the pointer rests on `target`, where the target was drawn:
    /// true on a move inside it, false on a move outside, a press or the
    /// wheel.
    fn hover_watch(target: Rect, hover: State<bool>) -> Callback<MouseEvent> {
        Callback::new(move |mouse: MouseEvent| {
            let inside = target.contains(Position::new(mouse.x, mouse.y));
            hover.set(mouse.kind == MouseKind::Move && inside);
        })
    }

    /// Whether the pointer has rested `delay` on the target, ticking only
    /// while it waits.
    fn use_rested(cx: &mut Cx, hover: bool, delay: Duration) -> bool {
        let since = cx.use_ref(|| None::<Duration>);
        let waiting = hover && since.borrow().is_none_or(|s| cx.now() < s + delay);
        let now = cx.use_tick(if waiting {
            Duration::from_millis(50)
        } else {
            Duration::from_secs(3600)
        });
        if !hover {
            *since.borrow_mut() = None;
            return false;
        }
        let start = *since.borrow_mut().get_or_insert(now);
        now >= start + delay
    }

    pub(super) struct Tooltip;

    impl Component for Tooltip {
        type Props = TipProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Tooltip::KEYS;

        fn render(&self, cx: &mut Cx, p: &TipProps) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            let focus = cx.use_focus();
            // Rendered again when its target moves, so the tip shows by
            // where the target is now.
            let target_at = cx.use_part(TARGET);
            let hover = cx.use_state(|| false);
            // Hidden by a key or Esc until the pointer and focus leave.
            let dismissed = cx.use_state(|| false);
            let rested = use_rested(cx, hover.get(), p.tip.delay);
            layer.watch(hover_watch(target_at, hover));
            let focused = p.tip.on_focus && focus.shown();
            if !hover.get() && !focused && dismissed.get() {
                dismissed.set(false);
            }
            let show = (rested || focused) && !dismissed.get() && !target_at.is_empty();
            let target = Element::from(Stack::new().child(Element::from(
                p.target.iter().fold(Stack::new(), Stack::child),
            )))
            .part(TARGET);
            let target = target.on_key(move |key: &KeyEvent| {
                if show {
                    dismissed.set(true);
                }
                if show && key.code == KeyCode::Esc {
                    Handled::Yes
                } else {
                    Handled::No
                }
            });
            let floats = if show {
                let tip = &p.tip;
                let mut rows: Vec<Element> = Vec::new();
                if let Some(title) = &tip.title {
                    let style = skin.ink(skin.glow()).patch(bold());
                    rows.push(Strip::new().fit(title.clone(), style).into());
                }
                let first = Element::from(Para::new(tip.text.clone(), skin.text()).max_lines(3));
                match &tip.shortcut {
                    Some(key) => rows.push(Flow::row(2).of([
                        first.hint(Grow),
                        Strip::new().seg(key.clone(), skin.ink(skin.glow())).into(),
                    ])),
                    None => rows.push(first),
                }
                if let Some(hint) = &tip.hint {
                    rows.push(Para::new(hint.clone(), skin.muted()).max_lines(3).into());
                }
                let place = Place {
                    anchor: Anchor::Beside(target_at, tip.placement),
                    width: Want::Measure(tip.max_width + INSET.0 * 2),
                    height: Want::Measure(u16::MAX),
                };
                let floating = Floating::new(panel(&skin, skin.glow(), Column::of(rows)), place);
                layer.show(Z::Tooltip, floating)
            } else {
                layer.hide()
            };
            Element::from(Stack::new().child(target).child(floats))
        }
    }

    pub(super) struct Popover;

    impl Component for Popover {
        type Props = PopProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Popover::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &PopProps) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            let target_at = cx.use_part(TARGET);
            let open = cx.use_state(|| p.open.unwrap_or(false));
            let seen = cx.use_ref(|| p.open);
            if *seen.borrow() != p.open {
                *seen.borrow_mut() = p.open;
                if let Some(want) = p.open {
                    if open.get() && !want {
                        fire(p.on_close.as_ref(), CloseReason::Code);
                    }
                    open.set(want);
                }
            }
            let hover = cx.use_state(|| false);
            let rested = use_rested(
                cx,
                hover.get() && p.opens_on == Opens::Hover,
                Duration::from_millis(500),
            );
            if p.opens_on == Opens::Hover {
                layer.watch(hover_watch(target_at, hover));
                if rested && !open.get() {
                    open.set(true);
                    fire(p.on_open.as_ref(), ());
                }
            }
            let close = {
                let on = p.on_close.clone();
                Callback::new(move |why: CloseReason| {
                    if open.get() {
                        open.set(false);
                        fire(on.as_ref(), why);
                    }
                })
            };
            let start = {
                let on = p.on_open.clone();
                Callback::new(move |()| {
                    if !open.get() {
                        open.set(true);
                        fire(on.as_ref(), ());
                    }
                })
            };
            let trigger = Element::from(p.trigger.iter().fold(Stack::new(), Stack::child));
            let opens = p.opens_on;
            let flip = {
                let (start, close) = (start.clone(), close.clone());
                move || {
                    if open.get() {
                        close.call(CloseReason::Trigger);
                    } else {
                        start.call(());
                    }
                }
            };
            let on_click = flip.clone();
            let trigger = Element::from(Stack::new().child(trigger))
                .part(TARGET)
                .on_key(move |key: &KeyEvent| {
                    let hit = match opens {
                        Opens::Click => is_press(key),
                        Opens::Key(c) => is_char(key, c),
                        Opens::Hover => false,
                    };
                    if hit {
                        flip();
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
                .on_click(move |mouse: &MouseEvent| {
                    if opens == Opens::Click && mouse.kind == MouseKind::Down {
                        on_click();
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            let floats = if open.get() && layer.hosted() {
                let edge = p.variant.map_or_else(|| skin.glow(), |v| skin.variant(v));
                let mut title = p.title.to_uppercase();
                if let Some(word) = p.variant.and_then(crate::alert::word) {
                    title = format!("{word}  {title}");
                }
                let head = Flow::row(2).of([
                    Element::from(Strip::new().fit(title, skin.ink(edge).patch(bold()))).hint(Grow),
                    Strip::new().seg("Esc", skin.ink(skin.glow())).into(),
                ]);
                let mut rows = vec![head];
                rows.extend(p.content.iter());
                let anchor = if skin.bp < Breakpoint::Sm {
                    Anchor::Sheet
                } else {
                    Anchor::Beside(target_at, p.placement)
                };
                let place = Place {
                    anchor,
                    width: Want::Measure(u16::MAX),
                    height: Want::Measure(u16::MAX),
                };
                let mut floating = Floating::new(panel(&skin, edge, Column::of(rows)), place);
                if p.dismiss_on_outside {
                    let close = close.clone();
                    floating.backdrop = true;
                    floating.on_backdrop = Some(Callback::new(move |()| {
                        close.call(CloseReason::Outside);
                    }));
                    floating.dim = false;
                }
                floating.modal = true;
                let close = close.clone();
                floating.on_key = Some(Rc::new(move |key: &KeyEvent| {
                    if key.code == KeyCode::Esc {
                        close.call(CloseReason::Esc);
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                }));
                layer.show(Z::Panel, floating)
            } else {
                layer.hide()
            };
            Element::from(Stack::new().child(trigger).child(floats))
        }
    }
}
