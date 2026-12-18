//! The book's widget key tables (`docs/engine/keys/widget-NAME.md`, made
//! by the docshots example) say what each widget's help says: every key
//! help lists, and none it leaves out.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/gallery/parts.rs"]
mod parts;

use std::path::PathBuf;

#[test]
fn each_widget_s_key_table_lists_what_its_help_lists() {
    let keys = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/engine/keys");
    let mut wrong = Vec::new();
    for (name, _) in parts::TABS {
        let Some(part) = parts::part(name) else {
            continue;
        };
        let path = keys.join(format!("widget-{name}.md"));
        let table = std::fs::read_to_string(&path).unwrap_or_default();
        let binds: Vec<_> = part
            .keymaps()
            .modes
            .into_iter()
            .flat_map(|mode| mode.binds)
            .collect();
        for bind in &binds {
            let row = format!("| {} |", bind.help.replace('|', "\\|"));
            let listed = binds
                .iter()
                .any(|other| !other.unlisted && other.help == bind.help);
            if listed != table.contains(&row) {
                wrong.push(format!(
                    "{name}: {:?} {}",
                    bind.help,
                    if listed { "missing" } else { "listed" }
                ));
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "make shots to write them again: {wrong:#?}"
    );
}
