//! `Autocomplete`: a text field whose options narrow as you type, picked
//! with the arrows, or taken as typed. See docs/forms/autocomplete.md.

mod imp;

use std::fmt;
use std::rc::Rc;

use i3tui_kernel::{Callback, Element, KeyAction, StreamSender, element};

use crate::base::{Common, Reporter, Sender, common_options, fire};
use crate::form::Field;
use crate::select::Matcher;
use crate::tag_input::Suggestion;

/// Options loaded for one query, by the number of the ask.
type Answered = (u64, Vec<Suggestion>);

/// Where the options for one query go, given to the function of
/// [`Autocomplete::load`]. Send it to another thread and answer from
/// there: the list says `Loading…` until it does.
#[derive(Clone)]
pub struct Reply {
    sender: StreamSender<Answered>,
    ask: u64,
}

impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reply")
            .field("ask", &self.ask)
            .finish_non_exhaustive()
    }
}

impl Reply {
    /// The options for the query it came with. Those for a query typed
    /// over since are dropped. False when the autocomplete is gone.
    pub fn send<I>(&self, options: I) -> bool
    where
        I: IntoIterator,
        I::Item: Into<Suggestion>,
    {
        let options = options.into_iter().map(Into::into).collect();
        self.sender.send((self.ask, options)).is_ok()
    }
}

/// Asks for the options of a query.
type Load = Rc<dyn Fn(&str, Reply)>;

/// A text field with a list of options under it that narrows as you
/// type. Pick one, or several as chips, or take what's typed.
#[derive(Clone)]
pub struct Autocomplete {
    props: Props,
    common: Common,
}

// Each bool is an option of its own, off or on, as the builder sets it.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone)]
struct Props {
    options: Vec<Suggestion>,
    value: Vec<String>,
    multiple: bool,
    free_solo: bool,
    loading: bool,
    clearable: bool,
    matcher: Matcher,
    label: Option<String>,
    placeholder: String,
    width: Option<u16>,
    load: Option<Load>,
    source: Option<String>,
    on_change: Option<Callback<String>>,
    on_choose: Option<Callback<Vec<String>>>,
    on_select: Option<Callback<String>>,
    report: Reporter,
    id: Option<String>,
}

impl PartialEq for Props {
    fn eq(&self, o: &Self) -> bool {
        let same_load = match (&self.load, &o.load) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_load
            && self.options == o.options
            && self.value == o.value
            && self.multiple == o.multiple
            && self.free_solo == o.free_solo
            && self.loading == o.loading
            && self.clearable == o.clearable
            && self.matcher == o.matcher
            && self.label == o.label
            && self.placeholder == o.placeholder
            && self.width == o.width
            && self.source == o.source
            && self.on_change == o.on_change
            && self.on_choose == o.on_choose
            && self.on_select == o.on_select
            && self.report == o.report
            && self.id == o.id
    }
}

impl Autocomplete {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("pick", &["Enter"], "pick the option, or take what's typed"),
        KeyAction::new(
            "next",
            &["Down", "Ctrl-n"],
            "open the list, or the option below",
        ),
        KeyAction::new("prev", &["Up", "Ctrl-p"], "the option above"),
        KeyAction::new(
            "remove-last",
            &["Backspace"],
            "remove the last chip, nothing typed",
        ),
        KeyAction::new(
            "left",
            &["Left"],
            "to the chips from the start of the text, or the chip before",
        ),
        KeyAction::new("right", &["Right"], "the chip after, on the chips"),
        KeyAction::new("remove", &["Delete"], "remove the chip, on the chips"),
        KeyAction::new("close", &["Esc"], "close the list, or back from the chips"),
    ];

    /// A field offering `options`, nothing chosen.
    #[must_use]
    pub fn new<I>(options: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Suggestion>,
    {
        Self {
            props: Props {
                options: options.into_iter().map(Into::into).collect(),
                value: Vec::new(),
                multiple: false,
                free_solo: false,
                loading: false,
                clearable: true,
                matcher: Matcher::Fuzzy,
                label: None,
                placeholder: String::new(),
                width: None,
                load: None,
                source: None,
                on_change: None,
                on_choose: None,
                on_select: None,
                report: Reporter::default(),
                id: None,
            },
            common: Common::default(),
        }
    }

    /// A field tied to one field of a form's value.
    #[must_use]
    pub fn bind<I>(field: Field<String>, options: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Suggestion>,
    {
        let now = field.get();
        Self::new(options)
            .value(now)
            .on_change(move |v| field.set(v))
    }

    /// The chosen option, or the text taken with `free_solo`. Empty for
    /// none.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        let value = value.into();
        self.props.value = if value.is_empty() {
            Vec::new()
        } else {
            vec![value]
        };
        self
    }

    /// The chosen options, when it's `multiple`.
    #[must_use]
    pub fn values(mut self, values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.props.value = values.into_iter().map(Into::into).collect();
        self
    }

    /// Choose several, each a chip in the field. Off by default.
    #[must_use]
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.props.multiple = multiple;
        self
    }

    /// A `×` at the right while there's a value or text, a click on it
    /// clearing both. On by default.
    #[must_use]
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.props.clearable = clearable;
        self
    }

    /// The options are only suggestions: whatever is typed can be the
    /// value. Off by default, when the value is always an option.
    #[must_use]
    pub fn free_solo(mut self, free_solo: bool) -> Self {
        self.props.free_solo = free_solo;
        self
    }

    /// The list says `Loading…` in place of options, for options the app
    /// is still getting.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.props.loading = loading;
        self
    }

    /// How what you type finds options. `Fuzzy` by default.
    #[must_use]
    pub fn matcher(mut self, matcher: Matcher) -> Self {
        self.props.matcher = matcher;
        self
    }

    /// Text above the field, or on its border below `Sm`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Shown while nothing is typed or chosen.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.props.placeholder = placeholder.into();
        self
    }

    /// The field this many cells wide.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.props.width = Some(cells);
        self
    }

    /// Asks `f` for the options as you type, with what's typed and where
    /// to send them. It's called on the drawing thread, so do the slow
    /// part elsewhere and answer from there; the list says `Loading…`
    /// until the answer comes. The options it gets aren't filtered again.
    #[must_use]
    pub fn load(mut self, f: impl Fn(&str, Reply) + 'static) -> Self {
        self.props.load = Some(Rc::new(f));
        self
    }

    /// Asks the runtime's source `name` for the options as you type: it
    /// sends `{"query": "…"}`, and takes `{"query": "…", "options": […]}`
    /// back, each option a string or `{"label", "group", "count",
    /// "note"}`. The list says `Loading…` until the answer comes.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.props.source = Some(name.into());
        self
    }

    /// Called with the value when it changes; empty when it's cleared.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    /// Called with every chosen option, in order, when it's `multiple`.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.props.on_choose = Some(Callback::new(f));
        self
    }

    /// Called with the option the arrows move onto.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(f));
        self
    }

    common_options!();
}

/// Tells its callbacks and `on_event` what happened.
#[derive(Clone)]
struct Tell {
    p: Rc<Props>,
    sender: Sender,
}

impl Tell {
    fn change(&self, value: String) {
        fire(self.p.on_change.as_ref(), value.clone());
        self.sender.send("change", value);
    }

    fn choose(&self, values: Vec<String>) {
        self.sender.send("choose", &values);
        fire(self.p.on_choose.as_ref(), values);
    }

    fn select(&self, option: String) {
        fire(self.p.on_select.as_ref(), option.clone());
        self.sender.send("select", option);
    }
}

impl From<Autocomplete> for Element {
    fn from(mut auto: Autocomplete) -> Self {
        auto.props.report = auto.common.reporter();
        auto.props.id.clone_from(&auto.common.id);
        auto.common.apply(element(imp::Autocomplete, auto.props))
    }
}
