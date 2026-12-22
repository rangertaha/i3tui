//! Mode: i3's or sway's binding mode as a badge. See
//! docs/components/mode.md.

use i3tui_kernel::{Element, component};
use i3tui_runtime::SourceRef;
use i3tui_theme::Variant;
use serde_json::Value;

use crate::base::{Common, common_options};

/// The binding mode of an i3 or sway source (`resize`, a config's own),
/// as a [`Badge`](crate::Badge). Nothing shows in the default mode.
#[derive(Clone)]
pub struct Mode {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    source: String,
    variant: Variant,
    id: Option<String>,
}

impl Default for Mode {
    fn default() -> Self {
        Self::new()
    }
}

impl Mode {
    /// The mode of the source `i3`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                source: "i3".to_owned(),
                variant: Variant::Warning,
                id: None,
            },
            common: Common::default(),
        }
    }

    /// The i3 source it reads, by its name under `[sources]`: `i3` by
    /// default.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.props.source = name.into();
        self
    }

    /// The badge's colour. `Warning` by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    common_options!();
}

impl From<Mode> for Element {
    fn from(mut mode: Mode) -> Self {
        mode.props.id.clone_from(&mode.common.id);
        mode.common.apply(component(render, mode.props))
    }
}

/// What a line on each topic it reads says of the mode.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Topic {
    /// A mode event: `{"change": "resize"}`.
    Mode,
    /// The answer to `{"get": "binding_state"}`: `{"reply": {"name": …}}`.
    State,
    /// The workspaces, which come on connecting: time to ask.
    Workspaces,
    /// i3 went or restarts: the default mode again.
    Shutdown,
}

const TOPICS: [(&str, Topic); 4] = [
    ("mode", Topic::Mode),
    ("binding_state", Topic::State),
    ("workspaces", Topic::Workspaces),
    ("shutdown", Topic::Shutdown),
];

/// Where asking the mode it's in has got, since the source last
/// connected.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// Not asked yet.
    No,
    /// Asked, the answer not in.
    Waiting,
    /// Answered, or a mode event came first and the answer is old.
    Done,
}

/// What it keeps between frames.
struct Kept {
    mode: String,
    ask: Ask,
}

impl Kept {
    /// Takes in `line`, on `topic`, asking `out` the mode when it's time.
    fn take(&mut self, topic: Topic, line: &Value, out: Option<&SourceRef>) {
        let name = |at: Option<&Value>| at.and_then(Value::as_str).map(str::to_owned);
        match topic {
            Topic::Mode => {
                if let Some(mode) = name(line.get("change")) {
                    self.mode = mode;
                    self.ask = self.ask.max_done();
                }
            }
            Topic::State if self.ask == Ask::Waiting => {
                if let Some(mode) = name(line.pointer("/reply/name")) {
                    self.mode = mode;
                    self.ask = Ask::Done;
                }
            }
            Topic::Workspaces if self.ask == Ask::No => {
                let asked = serde_json::json!({"get": "binding_state"});
                if out.is_some_and(|out| out.send(&asked).is_ok()) {
                    self.ask = Ask::Waiting;
                }
            }
            Topic::Shutdown => {
                "default".clone_into(&mut self.mode);
                self.ask = Ask::No;
            }
            // An old answer, or rows after it asked.
            Topic::State | Topic::Workspaces => {}
        }
    }
}

impl Ask {
    /// Done, if it was asked: an answer still to come is older than the
    /// event that came first.
    fn max_done(self) -> Self {
        match self {
            Self::No => Self::No,
            Self::Waiting | Self::Done => Self::Done,
        }
    }
}

fn render(cx: &mut i3tui_kernel::Cx, p: &Props) -> Element {
    use crate::Badge;
    use crate::base::Strip;
    use crate::rows::Feed;
    use crate::sourced::{events_to, use_source_lines, with_badge};

    let names: Vec<String> = TOPICS
        .iter()
        .map(|(topic, _)| format!("{}/{topic}", p.source))
        .collect();
    let lines = use_source_lines(cx, &names, p.id.as_deref());
    let feed = Feed::source(format!("{}/mode", p.source));
    let out = events_to(cx, &feed, Some(&p.source));
    // For a mode it joined late in, it asks the mode i3 is in each time
    // the source connects. In a ref, as each batch of lines renders it
    // anyway.
    let kept = cx.use_ref(|| Kept {
        mode: "default".to_owned(),
        ask: Ask::No,
    });
    let name = {
        let mut kept = kept.borrow_mut();
        for (at, line) in &lines {
            if let Some(&(_, topic)) = TOPICS.get(*at) {
                kept.take(topic, line, out.as_ref());
            }
        }
        kept.mode.clone()
    };
    let body: Element = if name.is_empty() || name == "default" {
        Strip::new().into()
    } else {
        Badge::new(name).variant(p.variant).into()
    };
    with_badge(cx, body, &feed, None)
}
