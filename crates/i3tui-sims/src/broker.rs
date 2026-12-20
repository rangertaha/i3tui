//! The broker: orders, amends and cancels in, statuses, fills and
//! positions out, against its own copy of the market.

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::Config;
use crate::clock::stamp;
use crate::market::{Market, money};

/// The most shares one order can be for.
pub const MAX_QTY: i64 = 100_000;

/// The most an order can be worth, in ticks.
pub const MAX_VALUE: i64 = 1_000_000_000;

/// Fills kept.
pub const FILLS_KEPT: usize = 200;

/// Orders kept.
pub const ORDERS_KEPT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Market,
    Limit,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tif {
    Day,
    Gtc,
    Ioc,
    Fok,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Working,
    PartFilled,
    Filled,
    Cancelled,
    Rejected,
}

impl Status {
    const fn name(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::PartFilled => "part-filled",
            Self::Filled => "filled",
            Self::Cancelled => "cancelled",
            Self::Rejected => "rejected",
        }
    }

    const fn live(self) -> bool {
        matches!(self, Self::Working | Self::PartFilled)
    }
}

/// One order, as kept.
#[derive(Clone, Debug)]
struct Order {
    n: u64,
    /// The symbol, side, type and time in force as they read, `""` when
    /// they weren't text.
    symbol: String,
    side_text: String,
    kind_text: String,
    tif_text: String,
    /// What they mean, set once the order's taken.
    at: usize,
    side: Side,
    kind: Kind,
    tif: Tif,
    qty: i64,
    price: Option<i64>,
    filled: i64,
    /// What it's filled for, in ticks.
    value: i64,
    status: Status,
    reason: String,
    time: i64,
    born: u64,
    triggered: bool,
}

impl Order {
    fn id(&self) -> String {
        format!("o{}", self.n)
    }

    fn row(&self) -> Value {
        let avg = if self.filled > 0 {
            four(self.value * 100 / self.filled)
        } else {
            Value::Null
        };
        json!({
            "key": self.id(),
            "id": self.id(),
            "symbol": self.symbol,
            "side": self.side_text,
            "type": self.kind_text,
            "tif": self.tif_text,
            "qty": self.qty,
            "price": self.price.map_or(Value::Null, money),
            "filled": self.filled,
            "avg": avg,
            "status": self.status.name(),
            "reason": self.reason,
            "time": stamp(self.time),
        })
    }
}

/// One symbol's position, in ticks.
#[derive(Clone, Copy, Debug, Default)]
struct Position {
    qty: i64,
    cost: i64,
    realized: i64,
}

impl Position {
    fn fill(&mut self, side: Side, q: i64, p: i64) {
        let way = if side == Side::Buy { 1 } else { -1 };
        if self.qty == 0 || self.qty.signum() == way {
            self.cost += q * p;
            self.qty += way * q;
            return;
        }
        let held = self.qty.abs();
        let closed = q.min(held);
        // cost * closed passes 2^63 on a big enough position.
        let part = i64::try_from(i128::from(self.cost) * i128::from(closed) / i128::from(held))
            .unwrap_or(i64::MAX);
        if self.qty > 0 {
            self.realized += closed * p - part;
        } else {
            self.realized += part - closed * p;
        }
        self.cost -= part;
        self.qty += way * closed;
        let left = q - closed;
        if left > 0 {
            self.cost = left * p;
            self.qty = way * left;
        }
        if self.qty == 0 {
            self.cost = 0;
        }
    }

    fn unrealized(&self, last: i64) -> i64 {
        if self.qty >= 0 {
            last * self.qty - self.cost
        } else {
            self.cost - last * self.qty.abs()
        }
    }
}

/// Ten-thousandths of a tick's 100, as a JSON number with four places.
#[allow(clippy::cast_precision_loss, reason = "prices stay far under 2^53")]
fn four(x: i64) -> Value {
    json!(x as f64 / 10_000.0)
}

/// `v` if it's text, `""` if it's anything else, `default` if it's missing.
fn text(v: Option<&Value>, default: &str) -> String {
    match v {
        None => default.to_owned(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => String::new(),
    }
}

/// A quantity's checks.
fn check_qty(v: Option<&Value>) -> Result<i64, String> {
    let whole = "quantity should be a whole number above 0";
    let v = v.ok_or(whole)?;
    let q = match (v.as_i64(), v.as_u64()) {
        (Some(q), _) => q,
        (None, Some(_)) => return Err(format!("quantity is over {MAX_QTY}")),
        _ => return Err(whole.to_owned()),
    };
    if q < 1 {
        return Err(whole.to_owned());
    }
    if q > MAX_QTY {
        return Err(format!("quantity is over {MAX_QTY}"));
    }
    Ok(q)
}

/// A price's range and tick checks, giving its ticks.
fn check_price(v: Option<&Value>) -> Result<i64, String> {
    let p = v
        .and_then(Value::as_f64)
        .filter(|p| *p > 0.0 && *p <= 1_000_000.0)
        .ok_or("price should be above 0 and at most 1000000")?;
    let x = p * 100.0;
    let t = x.round();
    if (x - t).abs() > 1e-6 {
        return Err("price isn't on a tick".to_owned());
    }
    #[allow(clippy::cast_possible_truncation, reason = "at most 10^8")]
    Ok(t as i64)
}

/// The band and stop checks of a limit's or a stop's price.
fn check_band(kind: Kind, side: Side, ticks: i64, last: i64) -> Result<(), String> {
    if (ticks - last).abs() * 10_000 > last * 1000 {
        return Err("price is more than 10% from the last".to_owned());
    }
    if kind == Kind::Stop
        && ((side == Side::Buy && ticks <= last) || (side == Side::Sell && ticks >= last))
    {
        return Err("a buy stop should be above the last, a sell stop below".to_owned());
    }
    Ok(())
}

fn check_value(qty: i64, price: i64) -> Result<(), String> {
    if qty * price > MAX_VALUE {
        return Err(format!("order value is over {}", MAX_VALUE / 100));
    }
    Ok(())
}

/// What a new order asked for, before it's checked.
struct Asked<'a> {
    symbol: String,
    side: String,
    kind: String,
    tif: String,
    qty: Option<&'a Value>,
    price: Option<&'a Value>,
}

impl<'a> Asked<'a> {
    fn read(event: &'a Value) -> Self {
        if let Some(order) = event.get("order") {
            let details = order.get("details").filter(|d| d.is_object());
            let get = |key: &str| details.and_then(|d| d.get(key));
            let symbol = details
                .and_then(|d| d.get("product"))
                .and_then(|p| p.get("id"))
                .and_then(|i| i.get("ticker"));
            let kind = text(get("orderType"), "limit");
            let price = match kind.as_str() {
                "limit" => get("limitPrice"),
                "stop" => get("stopPrice"),
                _ => None,
            };
            Self {
                symbol: text(Some(symbol.unwrap_or(&Value::Null)), ""),
                side: text(get("side"), ""),
                kind,
                tif: text(get("timeInForce"), "day"),
                qty: get("quantity"),
                price,
            }
        } else {
            Self {
                symbol: text(event.get("symbol"), ""),
                side: text(event.get("side"), ""),
                kind: text(event.get("type"), "limit"),
                tif: text(event.get("tif"), "day"),
                qty: event.get("qty"),
                price: event.get("price"),
            }
        }
    }
}

/// The broker.
#[derive(Clone, Debug)]
pub struct Broker {
    market: Market,
    /// Events waiting, with the step each goes at, in the order they came.
    pending: Vec<(u64, Value)>,
    orders: VecDeque<Order>,
    next_order: u64,
    fills: VecDeque<Value>,
    next_fill: u64,
    positions: Vec<Option<Position>>,
}

impl Broker {
    /// A broker on its own copy of the market `config` sets up, warmed up
    /// with it.
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let market = Market::open(config);
        let positions = vec![None; market.stocks().len()];
        Self {
            market,
            pending: Vec::new(),
            orders: VecDeque::new(),
            next_order: 1,
            fills: VecDeque::new(),
            next_fill: 1,
            positions,
        }
    }

    /// Its copy of the market.
    #[must_use]
    pub const fn market(&self) -> &Market {
        &self.market
    }

    /// Takes an event in. It goes at the step it names, or the next step
    /// if that's passed or it names none.
    pub fn receive(&mut self, event: Value) {
        let next = self.market.steps() + 1;
        let asked = event
            .get("step")
            .and_then(|s| s.as_u64().or_else(|| s.as_i64().map(|_| 0)));
        let due = asked.map_or(next, |s| s.max(next));
        self.pending.push((due, event));
    }

    /// Every topic's schema and rows: what a new reader gets first.
    #[must_use]
    pub fn snapshot(&self) -> Vec<Value> {
        let positions: Vec<Value> = (0..self.positions.len())
            .filter_map(|i| self.positions[i].map(|p| self.position_row(i, &p)))
            .collect();
        vec![
            json!({"topic": "orders", "schema": order_schema()}),
            json!({"topic": "orders", "rows": self.orders.iter().map(Order::row).collect::<Vec<_>>()}),
            json!({"topic": "fills", "schema": fill_schema()}),
            json!({"topic": "fills", "rows": self.fills}),
            json!({"topic": "positions", "schema": position_schema()}),
            json!({"topic": "positions", "rows": positions}),
        ]
    }

    /// Runs one step: the market's, then the events due, the fills and the
    /// positions. Gives its lines and its milliseconds.
    pub fn step(&mut self) -> (Vec<Value>, i64) {
        let moves = self.market.advance();
        let step = self.market.steps();
        let mut out = Vec::new();
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|(at, _)| *at <= step);
        self.pending = waiting;
        for (_, event) in due {
            self.apply(&event, &mut out);
        }
        let mut touched = vec![false; self.positions.len()];
        self.fill(step, &mut touched, &mut out);
        let mut stirred = vec![false; self.positions.len()];
        for &i in &moves.moved {
            stirred[i] = true;
        }
        let rows: Vec<Value> = (0..self.positions.len())
            .filter_map(|i| {
                let p = self.positions[i]?;
                (touched[i] || (stirred[i] && p.qty != 0)).then(|| self.position_row(i, &p))
            })
            .collect();
        if !rows.is_empty() {
            out.push(json!({"topic": "positions", "upsert": rows}));
        }
        (out, moves.dt)
    }

    fn position_row(&self, at: usize, p: &Position) -> Value {
        let s = &self.market.stocks()[at];
        let unrealized = p.unrealized(s.last);
        let avg = if p.qty == 0 {
            Value::Null
        } else {
            four(p.cost * 100 / p.qty.abs())
        };
        json!({
            "key": s.symbol,
            "symbol": s.symbol,
            "qty": p.qty,
            "avg": avg,
            "last": money(s.last),
            "unrealized": money(unrealized),
            "realized": money(p.realized),
            "pnl": money(unrealized + p.realized),
        })
    }

    fn apply(&mut self, event: &Value, out: &mut Vec<Value>) {
        match event.get("event").and_then(Value::as_str) {
            Some("order") => self.new_order(event, out),
            Some("amend") => self.amend(event, out),
            Some("cancel") => self.cancel(event, out),
            _ => {}
        }
    }

    fn new_order(&mut self, event: &Value, out: &mut Vec<Value>) {
        let asked = Asked::read(event);
        let mut order = Order {
            n: self.next_order,
            symbol: asked.symbol.clone(),
            side_text: asked.side.clone(),
            kind_text: asked.kind.clone(),
            tif_text: asked.tif.clone(),
            at: 0,
            side: Side::Buy,
            kind: Kind::Limit,
            tif: Tif::Day,
            qty: 0,
            price: None,
            filled: 0,
            value: 0,
            status: Status::Working,
            reason: String::new(),
            time: self.market.now(),
            born: self.market.steps(),
            triggered: false,
        };
        self.next_order += 1;
        if let Err(why) = self.check_new(&asked, &mut order) {
            order.status = Status::Rejected;
            order.reason = why;
        }
        out.push(json!({"topic": "orders", "upsert": [order.row()]}));
        self.orders.push_back(order);
        if self.orders.len() > ORDERS_KEPT
            && let Some(at) = self.orders.iter().position(|o| !o.status.live())
            && let Some(gone) = self.orders.remove(at)
        {
            out.push(json!({"topic": "orders", "remove": [gone.id()]}));
        }
    }

    /// Checks a new order in the spec's order, filling in `order` as each
    /// part reads.
    fn check_new(&self, asked: &Asked<'_>, order: &mut Order) -> Result<(), String> {
        order.at = self.market.find(&asked.symbol).ok_or("unknown symbol")?;
        order.side = match asked.side.as_str() {
            "buy" => Side::Buy,
            "sell" => Side::Sell,
            _ => return Err("side should be buy or sell".to_owned()),
        };
        order.kind = match asked.kind.as_str() {
            "market" => Kind::Market,
            "limit" => Kind::Limit,
            "stop" => Kind::Stop,
            _ => return Err("type should be market, limit or stop".to_owned()),
        };
        order.tif = match asked.tif.as_str() {
            "day" => Tif::Day,
            "gtc" => Tif::Gtc,
            "ioc" => Tif::Ioc,
            "fok" => Tif::Fok,
            _ => return Err("time in force should be day, gtc, ioc or fok".to_owned()),
        };
        order.qty = check_qty(asked.qty)?;
        let last = self.market.stocks()[order.at].last;
        let at = if order.kind == Kind::Market {
            last
        } else {
            let ticks = check_price(asked.price)?;
            order.price = Some(ticks);
            check_band(order.kind, order.side, ticks, last)?;
            ticks
        };
        check_value(order.qty, at)
    }

    /// The live order `event` names, or the alert that says it's none.
    fn live(&self, event: &Value, what: &str) -> Result<usize, Value> {
        let id = event.get("id").and_then(Value::as_str);
        let at = id.and_then(|id| {
            self.orders
                .iter()
                .position(|o| o.id() == id && o.status.live())
        });
        at.ok_or_else(|| {
            let shown = id.unwrap_or("?");
            alert(
                what,
                shown,
                id.unwrap_or(""),
                &format!("no live order {shown}"),
            )
        })
    }

    fn amend(&mut self, event: &Value, out: &mut Vec<Value>) {
        let at = match self.live(event, "amend") {
            Ok(at) => at,
            Err(line) => return out.push(line),
        };
        let order = &self.orders[at];
        let last = self.market.stocks()[order.at].last;
        let checked = (|| {
            let qty = match event.get("qty") {
                Some(v) => {
                    let q = check_qty(Some(v))?;
                    if q <= order.filled {
                        return Err(format!(
                            "quantity should be more than the {} filled",
                            order.filled
                        ));
                    }
                    q
                }
                None => order.qty,
            };
            let price = match (event.get("price"), order.kind) {
                (Some(v), Kind::Limit | Kind::Stop) => {
                    let ticks = check_price(Some(v))?;
                    check_band(order.kind, order.side, ticks, last)?;
                    Some(ticks)
                }
                _ => order.price,
            };
            check_value(qty, price.unwrap_or(last))?;
            Ok((qty, price))
        })();
        match checked {
            Ok((qty, price)) => {
                let now = self.market.now();
                let order = &mut self.orders[at];
                order.qty = qty;
                order.price = price;
                order.time = now;
                out.push(json!({"topic": "orders", "upsert": [order.row()]}));
            }
            Err(why) => {
                let id = order.id();
                out.push(alert("amend", &id, &id, &why));
            }
        }
    }

    fn cancel(&mut self, event: &Value, out: &mut Vec<Value>) {
        match self.live(event, "cancel") {
            Ok(at) => {
                let now = self.market.now();
                let order = &mut self.orders[at];
                order.status = Status::Cancelled;
                order.time = now;
                out.push(json!({"topic": "orders", "upsert": [order.row()]}));
            }
            Err(line) => out.push(line),
        }
    }

    /// Tries every live order, oldest first, against the inside levels.
    fn fill(&mut self, step: u64, touched: &mut [bool], out: &mut Vec<Value>) {
        let now = self.market.now();
        // What's left on each symbol's inside bid and ask this step.
        let mut room: Vec<[i64; 2]> = self
            .market
            .stocks()
            .iter()
            .map(|s| [s.sizes[0], s.sizes[crate::market::DEPTH]])
            .collect();
        for k in 0..self.orders.len() {
            if !self.orders[k].status.live() {
                continue;
            }
            let o = &self.orders[k];
            let s = &self.market.stocks()[o.at];
            let (last, bid, ask) = (s.last, s.bid(), s.ask());
            let buy = o.side == Side::Buy;
            let price = o.price.unwrap_or(last);
            let triggered = o.triggered
                || (o.kind == Kind::Stop && ((buy && last >= price) || (!buy && last <= price)));
            let fillable = match o.kind {
                Kind::Market => true,
                Kind::Stop => triggered,
                Kind::Limit => {
                    if buy {
                        ask <= price
                    } else {
                        bid >= price
                    }
                }
            };
            let fresh = o.born == step && matches!(o.tif, Tif::Ioc | Tif::Fok);
            let side = usize::from(buy);
            let left = o.qty - o.filled;
            let at_price = if buy { ask } else { bid };
            let symbol_at = o.at;
            self.orders[k].triggered = triggered;
            if fresh
                && self.orders[k].tif == Tif::Fok
                && (!fillable || left > room[symbol_at][side])
            {
                self.end(k, now, out);
                continue;
            }
            let q = if fillable {
                left.min(room[symbol_at][side])
            } else {
                0
            };
            if q > 0 {
                room[symbol_at][side] -= q;
                self.fill_one(k, q, at_price, now, out);
                touched[symbol_at] = true;
            }
            if fresh && self.orders[k].status.live() {
                self.end(k, now, out);
            }
        }
    }

    /// Cancels order `k`, an `ioc` or `fok` that couldn't all fill.
    fn end(&mut self, k: usize, now: i64, out: &mut Vec<Value>) {
        let order = &mut self.orders[k];
        order.status = Status::Cancelled;
        order.time = now;
        out.push(json!({"topic": "orders", "upsert": [order.row()]}));
    }

    fn fill_one(&mut self, k: usize, q: i64, p: i64, now: i64, out: &mut Vec<Value>) {
        let order = &mut self.orders[k];
        order.filled += q;
        order.value += q * p;
        order.status = if order.filled == order.qty {
            Status::Filled
        } else {
            Status::PartFilled
        };
        order.time = now;
        let id = format!("f{}", self.next_fill);
        self.next_fill += 1;
        let fill = json!({
            "key": id,
            "id": id,
            "order": order.id(),
            "symbol": order.symbol,
            "side": order.side_text,
            "qty": q,
            "price": money(p),
            "time": stamp(now),
        });
        let (side, at, row) = (order.side, order.at, order.row());
        out.push(json!({"topic": "fills", "upsert": [fill.clone()]}));
        self.fills.push_back(fill);
        if self.fills.len() > FILLS_KEPT
            && let Some(gone) = self.fills.pop_front()
        {
            out.push(json!({"topic": "fills", "remove": [gone["key"]]}));
        }
        out.push(json!({"topic": "orders", "upsert": [row]}));
        self.positions[at].get_or_insert_default().fill(side, q, p);
    }
}

/// An amend or a cancel that failed, as an alert on the orders topic.
fn alert(what: &str, shown: &str, row: &str, why: &str) -> Value {
    json!({"topic": "orders", "alert": {"level": "warn", "text": format!("{what} {shown}: {why}"), "row": row}})
}

fn order_schema() -> Value {
    json!({"title": "Orders", "columns": [
        {"key": "id", "name": "Id", "display": true},
        {"key": "symbol", "name": "Symbol"},
        {"key": "side", "name": "Side"},
        {"key": "type", "name": "Type"},
        {"key": "tif", "name": "TIF"},
        {"key": "qty", "name": "Qty", "type": "number"},
        {"key": "price", "name": "Price", "type": "number"},
        {"key": "filled", "name": "Filled", "type": "number"},
        {"key": "avg", "name": "Avg", "type": "number"},
        {"key": "status", "name": "Status"},
        {"key": "reason", "name": "Reason"},
        {"key": "time", "name": "Time", "type": "time"},
    ]})
}

fn fill_schema() -> Value {
    json!({"title": "Fills", "columns": [
        {"key": "id", "name": "Id", "display": true},
        {"key": "order", "name": "Order"},
        {"key": "symbol", "name": "Symbol"},
        {"key": "side", "name": "Side"},
        {"key": "qty", "name": "Qty", "type": "number"},
        {"key": "price", "name": "Price", "type": "number"},
        {"key": "time", "name": "Time", "type": "time"},
    ]})
}

fn position_schema() -> Value {
    json!({"title": "Positions", "columns": [
        {"key": "symbol", "name": "Symbol", "display": true},
        {"key": "qty", "name": "Qty", "type": "number", "sign": true},
        {"key": "avg", "name": "Avg", "type": "number"},
        {"key": "last", "name": "Last", "type": "number", "trend": true},
        {"key": "unrealized", "name": "Unrealized", "type": "number", "sign": true},
        {"key": "realized", "name": "Realized", "type": "number", "sign": true},
        {"key": "pnl", "name": "P&L", "type": "number", "sign": true},
    ]})
}
