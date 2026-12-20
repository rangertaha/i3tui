//! Contexts read back the same, `same_context` reads the same either
//! way round, and a bad directory is refused with a reason.

use i3tui_fdc3::{Context, Directory, same_context};
use proptest::prelude::*;
use serde_json::{Value, json};

fn id_value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        Just(json!("AAPL")),
        Just(json!("MSFT")),
        Just(json!(1)),
        Just(json!(1.0)),
    ]
}

fn context() -> impl Strategy<Value = Value> {
    (
        prop_oneof![
            Just(json!("fdc3.instrument")),
            Just(json!("fdc3.contact")),
            Just(json!(7))
        ],
        proptest::option::of(proptest::collection::btree_map(
            prop_oneof![Just("ticker"), Just("ISIN"), Just("email")],
            id_value(),
            0..3,
        )),
        proptest::option::of(prop_oneof![
            Just(json!("Apple")),
            Just(json!("Microsoft")),
            Just(Value::Null)
        ]),
    )
        .prop_map(|(kind, id, name)| {
            let mut object = serde_json::Map::new();
            object.insert("type".into(), kind);
            if let Some(id) = id {
                object.insert("id".into(), json!(id));
            }
            if let Some(name) = name {
                object.insert("name".into(), name);
            }
            Value::Object(object)
        })
}

proptest! {
    #[test]
    fn same_context_reads_the_same_either_way(a in context(), b in context()) {
        prop_assert_eq!(same_context(&a, &b), same_context(&b, &a), "{} {}", a, b);
    }

    #[test]
    fn a_context_reads_back_as_itself(a in context()) {
        if let Ok(context) = Context::from_json(a.clone()) {
            let text = serde_json::to_string(&context).unwrap_or_default();
            let read: Result<Context, _> = serde_json::from_str(&text);
            prop_assert_eq!(read.ok(), Some(context));
        }
    }

    #[test]
    fn any_directory_text_is_read_or_refused(text in "(\\[\\[app\\]\\]|name = \"a\"|start = \\{ component = \"x\" \\}|intents = \\[\\{ name = \"V\" \\}\\]|title = 1|\\n|=|\")*") {
        let _ = Directory::from_toml(&text);
    }
}

#[test]
fn an_empty_id_falls_back_to_names_the_same_either_way() {
    let a = json!({"type": "fdc3.instrument", "id": {}, "name": "Apple"});
    let b = json!({"type": "fdc3.instrument", "id": {"ticker": "AAPL"}, "name": "Apple"});
    assert_eq!(same_context(&a, &b), same_context(&b, &a));
}

#[test]
fn a_directory_with_an_app_twice_or_unnamed_is_refused() {
    let twice = "[[app]]\nname = \"charts\"\n[[app]]\nname = \"charts\"\n";
    assert!(Directory::from_toml(twice).is_err(), "twice");
    assert!(
        Directory::from_toml("[[app]]\nname = \"\"\n").is_err(),
        "unnamed"
    );
    let intent = "[[app]]\nname = \"a\"\nintents = [{ name = \"\" }]\n";
    assert!(Directory::from_toml(intent).is_err(), "an intent unnamed");
    assert!(Directory::from_toml("[[app]]\nname = \"a\"\n[[app]]\nname = \"b\"\n").is_ok());
}

#[test]
fn directories_merged_keep_one_app_a_name_the_later_one() {
    let read = |text: &str| Directory::from_toml(text).unwrap_or_default();
    let mut apps = read("[[app]]\nname = \"charts\"\ntitle = \"Old\"\n[[app]]\nname = \"news\"\n");
    apps.merge(read(
        "[[app]]\nname = \"charts\"\ntitle = \"New\"\n[[app]]\nname = \"blotter\"\n",
    ));
    let names: Vec<&str> = apps.apps.iter().map(|app| app.name.as_str()).collect();
    assert_eq!(names, ["charts", "news", "blotter"]);
    assert_eq!(
        apps.app("charts").map(i3tui_fdc3::AppRecord::title),
        Some("New")
    );
}

#[test]
fn a_price_that_isnt_a_number_never_goes_out() {
    let valuation = Context::valuation().value(-0.0).price(f64::NAN);
    let sent = serde_json::to_value(&valuation).unwrap_or_default();
    assert_eq!(sent["value"], json!(0.0));
    assert!(sent.get("price").is_none(), "{sent}");
    let held = Context::position().holding(f64::INFINITY);
    let sent = serde_json::to_value(&held).unwrap_or_default();
    assert_eq!(sent["holding"], json!(f64::MAX));
}
