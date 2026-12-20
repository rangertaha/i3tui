//! The standard context types FDC3 2.2 names, as serde types with
//! builders. Each turns into a [`Context`](crate::Context) with `into()`.

use i3tui_num::Finite;
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A context's identifiers, by FDC3's names (`ticker`, `ISIN`, `email`).
pub type Ids = BTreeMap<String, String>;

/// One of the standard context types, by its `type`.
pub trait StandardContext: Serialize + DeserializeOwned {
    /// Its `type`, like `fdc3.instrument`.
    const TYPE: &'static str;
}

/// A standard type: a struct whose `type` field is always its own, so
/// it nests inside another context as FDC3 writes it.
macro_rules! standard {
    ($(#[$meta:meta])* $name:ident = $kind:literal { $($(#[$fmeta:meta])* $field:ident: $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        pub struct $name {
            #[serde(rename = "type")]
            kind: String,
            $($(#[$fmeta])* pub $field: $ty,)*
        }

        impl Default for $name {
            fn default() -> Self {
                Self {
                    kind: $kind.to_owned(),
                    $($field: Default::default(),)*
                }
            }
        }

        impl StandardContext for $name {
            const TYPE: &'static str = $kind;
        }
    };
}

/// A builder for an optional `name`.
macro_rules! named {
    ($($name:ident),*) => {$(
        impl $name {
            /// Its name, as shown.
            #[must_use]
            pub fn name(mut self, name: impl Into<String>) -> Self {
                self.name = Some(name.into());
                self
            }
        }
    )*};
}

/// A builder for one identifier in an `id` map.
macro_rules! identified {
    ($($name:ident),*) => {$(
        impl $name {
            /// Sets identifier `key` to `value`.
            #[must_use]
            pub fn id(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
                self.id.insert(key.into(), value.into());
                self
            }
        }
    )*};
}

standard! {
    /// `fdc3.instrument`: a financial instrument.
    Instrument = "fdc3.instrument" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
        /// Where it trades (`MIC`, `name`, `COUNTRY_ISOALPHA2`).
        #[serde(skip_serializing_if = "Option::is_none")]
        market: Option<BTreeMap<String, String>>,
    }
}

standard! {
    /// `fdc3.instrumentList`: several instruments.
    InstrumentList = "fdc3.instrumentList" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        #[serde(skip_serializing_if = "Ids::is_empty")]
        id: Ids,
        /// The instruments.
        instruments: Vec<Instrument>,
    }
}

standard! {
    /// `fdc3.contact`: a person.
    Contact = "fdc3.contact" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
    }
}

standard! {
    /// `fdc3.contactList`: several people.
    ContactList = "fdc3.contactList" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        #[serde(skip_serializing_if = "Ids::is_empty")]
        id: Ids,
        /// The contacts.
        contacts: Vec<Contact>,
    }
}

standard! {
    /// `fdc3.organization`: a company or other body.
    Organization = "fdc3.organization" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
    }
}

standard! {
    /// `fdc3.country`: a country.
    Country = "fdc3.country" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
    }
}

standard! {
    /// `fdc3.position`: a holding of one instrument.
    Position = "fdc3.position" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        #[serde(skip_serializing_if = "Ids::is_empty")]
        id: Ids,
        /// The instrument held.
        instrument: Instrument,
        /// How much is held, negative when short.
        holding: Finite,
    }
}

standard! {
    /// `fdc3.portfolio`: several positions.
    Portfolio = "fdc3.portfolio" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        #[serde(skip_serializing_if = "Ids::is_empty")]
        id: Ids,
        /// The positions.
        positions: Vec<Position>,
    }
}

standard! {
    /// `fdc3.order`: an order, by its ids.
    Order = "fdc3.order" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
        /// What the order is for, as the sender writes it.
        #[serde(skip_serializing_if = "Option::is_none")]
        details: Option<Value>,
    }
}

standard! {
    /// `fdc3.trade`: a trade, by its ids.
    Trade = "fdc3.trade" {
        /// Its name, as shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Its identifiers.
        id: Ids,
        /// What was traded, an `fdc3.product`.
        #[serde(skip_serializing_if = "Option::is_none")]
        product: Option<Value>,
    }
}

standard! {
    /// `fdc3.timeRange`: a span of time, either end open.
    TimeRange = "fdc3.timeRange" {
        /// Its start, ISO 8601.
        #[serde(skip_serializing_if = "Option::is_none")]
        start_time: Option<String>,
        /// Its end, ISO 8601.
        #[serde(skip_serializing_if = "Option::is_none")]
        end_time: Option<String>,
    }
}

standard! {
    /// `fdc3.valuation`: what something is worth.
    Valuation = "fdc3.valuation" {
        /// The value.
        value: Finite,
        /// The price per unit.
        #[serde(skip_serializing_if = "Option::is_none")]
        price: Option<Finite>,
        /// The currency, ISO 4217 (`USD`).
        #[serde(rename = "CURRENCY_ISOCODE")]
        currency: String,
        /// When it was valued, ISO 8601.
        #[serde(skip_serializing_if = "Option::is_none")]
        valuation_time: Option<String>,
        /// When the valuation stops holding, ISO 8601.
        #[serde(skip_serializing_if = "Option::is_none")]
        expiry_time: Option<String>,
    }
}

standard! {
    /// `fdc3.chart`: instruments to chart, over a time range.
    Chart = "fdc3.chart" {
        /// The instruments.
        instruments: Vec<Instrument>,
        /// The time range shown.
        #[serde(skip_serializing_if = "Option::is_none")]
        range: Option<TimeRange>,
        /// `line`, `bar`, `candle` and the like.
        #[serde(skip_serializing_if = "Option::is_none")]
        style: Option<String>,
    }
}

standard! {
    /// `fdc3.email`: an email to write.
    Email = "fdc3.email" {
        /// An `fdc3.contact` or `fdc3.contactList`.
        #[serde(skip_serializing_if = "Option::is_none")]
        recipients: Option<Value>,
        /// Its subject line.
        #[serde(skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
        /// Its text.
        #[serde(skip_serializing_if = "Option::is_none")]
        text_body: Option<String>,
    }
}

standard! {
    /// `fdc3.nothing`: no context, for an intent that needs none.
    Nothing = "fdc3.nothing" {}
}

named!(
    Instrument,
    InstrumentList,
    Contact,
    ContactList,
    Organization,
    Country,
    Position,
    Portfolio,
    Order,
    Trade
);
identified!(
    Instrument,
    InstrumentList,
    Contact,
    ContactList,
    Organization,
    Country,
    Position,
    Portfolio,
    Order,
    Trade
);

impl Instrument {
    /// Its ticker (`AAPL`).
    #[must_use]
    pub fn ticker(self, ticker: impl Into<String>) -> Self {
        self.id("ticker", ticker)
    }

    /// Its ISIN.
    #[must_use]
    pub fn isin(self, isin: impl Into<String>) -> Self {
        self.id("ISIN", isin)
    }
}

impl InstrumentList {
    /// Adds an instrument.
    #[must_use]
    pub fn instrument(mut self, instrument: Instrument) -> Self {
        self.instruments.push(instrument);
        self
    }
}

impl Contact {
    /// Their email address.
    #[must_use]
    pub fn email(self, email: impl Into<String>) -> Self {
        self.id("email", email)
    }
}

impl ContactList {
    /// Adds a contact.
    #[must_use]
    pub fn contact(mut self, contact: Contact) -> Self {
        self.contacts.push(contact);
        self
    }
}

impl Organization {
    /// Its Legal Entity Identifier.
    #[must_use]
    pub fn lei(self, lei: impl Into<String>) -> Self {
        self.id("LEI", lei)
    }
}

impl Country {
    /// Its two-letter ISO 3166 code (`GB`).
    #[must_use]
    pub fn iso_alpha2(self, code: impl Into<String>) -> Self {
        self.id("COUNTRY_ISOALPHA2", code)
    }
}

impl Position {
    /// The instrument held.
    #[must_use]
    pub fn instrument(mut self, instrument: Instrument) -> Self {
        self.instrument = instrument;
        self
    }

    /// How much is held, negative when short. A NaN is none, and an
    /// infinity the largest finite number.
    #[must_use]
    pub const fn holding(mut self, holding: f64) -> Self {
        self.holding = Finite::lossy(holding);
        self
    }
}

impl Portfolio {
    /// Adds a position.
    #[must_use]
    pub fn position(mut self, position: Position) -> Self {
        self.positions.push(position);
        self
    }
}

impl Order {
    /// What the order is for.
    #[must_use]
    pub fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }
}

impl Trade {
    /// What was traded, an `fdc3.product`.
    #[must_use]
    pub fn product(mut self, product: Value) -> Self {
        self.product = Some(product);
        self
    }
}

impl TimeRange {
    /// Its start, ISO 8601.
    #[must_use]
    pub fn start(mut self, at: impl Into<String>) -> Self {
        self.start_time = Some(at.into());
        self
    }

    /// Its end, ISO 8601.
    #[must_use]
    pub fn end(mut self, at: impl Into<String>) -> Self {
        self.end_time = Some(at.into());
        self
    }
}

impl Valuation {
    /// The value. A NaN is none, and an infinity the largest finite
    /// number.
    #[must_use]
    pub const fn value(mut self, value: f64) -> Self {
        self.value = Finite::lossy(value);
        self
    }

    /// The price per unit. A NaN leaves it out, and an infinity is the
    /// largest finite number.
    #[must_use]
    pub const fn price(mut self, price: f64) -> Self {
        self.price = Finite::saturating(price);
        self
    }

    /// The currency, ISO 4217 (`USD`).
    #[must_use]
    pub fn currency(mut self, code: impl Into<String>) -> Self {
        self.currency = code.into();
        self
    }
}

impl Chart {
    /// Adds an instrument to chart.
    #[must_use]
    pub fn instrument(mut self, instrument: Instrument) -> Self {
        self.instruments.push(instrument);
        self
    }

    /// The time range shown.
    #[must_use]
    pub fn range(mut self, range: TimeRange) -> Self {
        self.range = Some(range);
        self
    }

    /// `line`, `bar`, `candle` and the like.
    #[must_use]
    pub fn style(mut self, style: impl Into<String>) -> Self {
        self.style = Some(style.into());
        self
    }
}

impl Email {
    /// Who it's to, a contact or a contact list.
    #[must_use]
    pub fn to(mut self, recipients: impl Into<crate::Context>) -> Self {
        self.recipients = Some(recipients.into().into_json());
        self
    }

    /// Its subject line.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Its text.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.text_body = Some(body.into());
        self
    }
}
