//! Contexts: what's being talked about, a JSON object with a `type`.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::types::{
    Chart, Contact, ContactList, Country, Email, Instrument, InstrumentList, Nothing, Order,
    Organization, Portfolio, Position, StandardContext, TimeRange, Trade, Valuation,
};

/// An FDC3 context: a JSON object with a string `type`, like
/// `{"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}`.
///
/// The standard types have builders here (`Context::instrument()`), and
/// any other type works as plain JSON ([`Context::from_json`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Context(Value);

/// Why some JSON isn't a context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextError {
    /// It isn't a JSON object.
    NotAnObject,
    /// It has no string `type`.
    NoType,
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnObject => f.write_str("a context is a JSON object"),
            Self::NoType => f.write_str("a context has a string \"type\""),
        }
    }
}

impl std::error::Error for ContextError {}

impl Context {
    /// `json` as a context, when it's an object with a string `type`.
    pub fn from_json(json: Value) -> Result<Self, ContextError> {
        let object = json.as_object().ok_or(ContextError::NotAnObject)?;
        if !object.get("type").is_some_and(Value::is_string) {
            return Err(ContextError::NoType);
        }
        Ok(Self(json))
    }

    /// Its type, like `fdc3.instrument`.
    #[must_use]
    pub fn kind(&self) -> &str {
        self.0["type"].as_str().unwrap_or_default()
    }

    /// Whether it's of type `kind`. `*` is any type.
    #[must_use]
    pub fn is(&self, kind: &str) -> bool {
        kind == "*" || self.kind() == kind
    }

    /// Its `name`, if it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0["name"].as_str()
    }

    /// Its identifier `key` (`ticker`, `ISIN`, `email`), if it has it.
    #[must_use]
    pub fn id(&self, key: &str) -> Option<String> {
        self.0["id"][key].as_str().map(str::to_owned)
    }

    /// Whether it's about the same thing as `other`, by
    /// [`same_context`].
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        same_context(&self.0, &other.0)
    }

    /// The JSON it is.
    #[must_use]
    pub const fn as_json(&self) -> &Value {
        &self.0
    }

    /// The JSON it is, taken.
    #[must_use]
    pub fn into_json(self) -> Value {
        self.0
    }

    /// It as the standard type `T`, when it's of `T`'s type and reads as
    /// one.
    #[must_use]
    pub fn to<T: StandardContext>(&self) -> Option<T> {
        if self.kind() != T::TYPE {
            return None;
        }
        serde_json::from_value(self.0.clone()).ok()
    }

    /// An `fdc3.instrument` to fill in.
    #[must_use]
    pub fn instrument() -> Instrument {
        Instrument::default()
    }

    /// An `fdc3.instrumentList` to fill in.
    #[must_use]
    pub fn instrument_list() -> InstrumentList {
        InstrumentList::default()
    }

    /// An `fdc3.contact` to fill in.
    #[must_use]
    pub fn contact() -> Contact {
        Contact::default()
    }

    /// An `fdc3.contactList` to fill in.
    #[must_use]
    pub fn contact_list() -> ContactList {
        ContactList::default()
    }

    /// An `fdc3.organization` to fill in.
    #[must_use]
    pub fn organization() -> Organization {
        Organization::default()
    }

    /// An `fdc3.country` to fill in.
    #[must_use]
    pub fn country() -> Country {
        Country::default()
    }

    /// An `fdc3.position` to fill in.
    #[must_use]
    pub fn position() -> Position {
        Position::default()
    }

    /// An `fdc3.portfolio` to fill in.
    #[must_use]
    pub fn portfolio() -> Portfolio {
        Portfolio::default()
    }

    /// An `fdc3.order` to fill in.
    #[must_use]
    pub fn order() -> Order {
        Order::default()
    }

    /// An `fdc3.trade` to fill in.
    #[must_use]
    pub fn trade() -> Trade {
        Trade::default()
    }

    /// An `fdc3.timeRange` to fill in.
    #[must_use]
    pub fn time_range() -> TimeRange {
        TimeRange::default()
    }

    /// An `fdc3.valuation` to fill in.
    #[must_use]
    pub fn valuation() -> Valuation {
        Valuation::default()
    }

    /// An `fdc3.chart` to fill in.
    #[must_use]
    pub fn chart() -> Chart {
        Chart::default()
    }

    /// An `fdc3.email` to fill in.
    #[must_use]
    pub fn email() -> Email {
        Email::default()
    }

    /// `fdc3.nothing`, the context for an intent that needs none.
    #[must_use]
    pub fn nothing() -> Self {
        Nothing::default().into()
    }
}

impl<T: StandardContext> From<T> for Context {
    fn from(value: T) -> Self {
        // Every standard type serializes to an object with its type, so
        // the fallback is only there to have no panic path.
        let json =
            serde_json::to_value(value).unwrap_or_else(|_| serde_json::json!({ "type": T::TYPE }));
        Self(json)
    }
}

impl TryFrom<Value> for Context {
    type Error = ContextError;

    fn try_from(json: Value) -> Result<Self, Self::Error> {
        Self::from_json(json)
    }
}

impl From<Context> for Value {
    fn from(context: Context) -> Self {
        context.0
    }
}

impl<'de> Deserialize<'de> for Context {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Value::deserialize(deserializer)?;
        Self::from_json(json).map_err(serde::de::Error::custom)
    }
}

/// Whether FDC3 contexts `a` and `b` are of the same thing: one type,
/// and an identifier both have with the same value (FDC3's matching: a
/// ticker in one and a ticker and an ISIN in the other is a match).
/// Contexts with no identifiers match on their names. It reads the same
/// either way round.
#[must_use]
pub fn same_context(a: &Value, b: &Value) -> bool {
    if a["type"] != b["type"] || !a["type"].is_string() {
        return false;
    }
    // An identifier is one with a value: `"ticker": null` is none.
    let ids = |context: &Value| -> Vec<(String, Value)> {
        context["id"].as_object().map_or_else(Vec::new, |ids| {
            ids.iter()
                .filter(|(_, id)| !id.is_null())
                .map(|(name, id)| (name.clone(), id.clone()))
                .collect()
        })
    };
    let (mine, theirs) = (ids(a), ids(b));
    if mine.is_empty() || theirs.is_empty() {
        return a["name"].is_string() && a["name"] == b["name"];
    }
    mine.iter().any(|id| theirs.contains(id))
}
