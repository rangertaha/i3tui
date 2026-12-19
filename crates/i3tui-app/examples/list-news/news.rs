//! The news the `list-news` example streams, and the docs' List picture
//! draws: a schema, a snapshot of six articles, and headlines to send as
//! new ones.

use serde_json::{Value, json};

/// The articles' fields and the action on a row. The headline is the one
/// a row shows, sentiment colours the row as it moves, and `url` has an
/// action of its own.
pub(crate) fn schema() -> Value {
    json!({"schema": {"title": "News", "columns": [
        {"key": "headline", "display": true},
        {"key": "source"},
        {"key": "time", "type": "time"},
        {"key": "sentiment", "type": "number", "trend": true, "sign": true},
        {"key": "symbols"},
        {"key": "author"},
        {"key": "summary"},
        {"key": "url", "actions": [{"key": "b", "name": "Open in the browser"}]},
    ], "actions": [
        {"key": "c", "name": "Chart its symbols", "intent": "ViewChart"},
    ]}})
}

/// One article.
#[allow(clippy::too_many_arguments, reason = "one line an article reads best")]
pub(crate) fn article(
    key: &str,
    headline: &str,
    source: &str,
    time: &str,
    sentiment: f64,
    symbols: &[&str],
    author: (&str, &str),
    summary: &str,
    url: &str,
) -> Value {
    json!({
        "key": key,
        "headline": headline,
        "source": source,
        "time": time,
        "sentiment": sentiment,
        "symbols": symbols,
        "author": {"name": author.0, "desk": author.1},
        "summary": summary,
        "url": url,
    })
}

/// The first six articles, as a snapshot.
pub(crate) fn snapshot() -> Value {
    json!({"rows": [
        article("n1", "Minister backs Santos port deal", "Reuters", "2026-12-19T09:15:00Z",
            0.62, &["PBR", "VALE"], ("Bo Lindqvist", "Stockholm"),
            "The energy minister said the deal would go ahead this quarter.",
            "https://reuters.com/p/8812"),
        article("n2", "Dockers walk out over night shifts", "AP", "2026-12-19T09:10:00Z",
            -0.71, &["ZIM"], ("Joao Silva", "Santos"),
            "Ships wait off the coast as talks stall.", "https://apnews.com/a/1931"),
        article("n3", "Chip maker lifts its guidance", "Bloomberg", "2026-12-19T09:20:00Z",
            0.83, &["NVDA", "TSM"], ("Chen Wei", "Shanghai"),
            "Data centre demand beat what it planned for.", "https://bloomberg.com/n/4410"),
        article("n4", "Regulator opens probe into carmaker", "Reuters", "2026-12-19T09:25:00Z",
            -0.88, &["TSLA"], ("Dara Byrne", "Dublin"),
            "The probe covers driver assist claims.", "https://reuters.com/p/8840"),
        article("n5", "Cocoa slips as rain helps the crop", "FT", "2026-12-19T09:05:00Z",
            -0.22, &["CC1"], ("Kofi Mensah", "Accra"),
            "West African farms had a wet week.", "https://ft.com/c/2207"),
        article("n6", "Streaming service adds 9m members", "AP", "2026-12-19T09:01:40Z",
            0.54, &["NFLX"], ("Ada Okafor", "Lagos"),
            "Ads tier drove most of the growth.", "https://apnews.com/a/1874"),
    ]})
}

/// The alert the carmaker probe carries.
pub(crate) fn alert() -> Value {
    json!({"alert": {"level": "error", "text": "Probe opened", "row": "n4"}})
}

/// Headlines sent as new articles, with their source, sentiment and
/// symbols.
pub(crate) const FRESH: [(&str, &str, f64, &[&str]); 10] = [
    ("Port strike talks resume", "Reuters", 0.31, &["ZIM"]),
    (
        "Cloud prices cut again",
        "Bloomberg",
        -0.35,
        &["AMZN", "MSFT"],
    ),
    ("Shipping rates hit a 3 month high", "FT", 0.44, &["MAERSK"]),
    ("Bank fined over trading desk", "AP", -0.66, &["JPM"]),
    (
        "Oil steady ahead of OPEC meeting",
        "Reuters",
        0.05,
        &["CL1"],
    ),
    ("Airline orders 40 new jets", "Bloomberg", 0.58, &["BA"]),
    ("Copper falls on weak factory data", "FT", -0.47, &["HG1"]),
    ("Chip export rules eased", "Reuters", 0.7, &["NVDA", "AMD"]),
    ("Retailer warns on holiday sales", "AP", -0.52, &["TGT"]),
    ("Lithium miner doubles output", "Bloomberg", 0.41, &["ALB"]),
];

/// The reporters new articles are by, and their desks.
pub(crate) const DESKS: [(&str, &str); 4] = [
    ("Elif Demir", "Istanbul"),
    ("Lena Vogel", "Hamburg"),
    ("Kofi Mensah", "Accra"),
    ("Chen Wei", "Shanghai"),
];
