//! The chart's page lists its actions as its `KEYS` has them, in the
//! table the components' pages use.

use std::fmt::Write as _;

use i3tui_charts::{EdgeChart, FinanceChart};

#[test]
fn the_page_lists_the_actions_as_keys_has_them() {
    let mut want = String::from(
        "<!-- actions: FinanceChart -->\n`FinanceChart`'s actions, remapped in \
         `[keys.financechart]` (see [Keys](../customize/app-config.md#keys)):\n\n\
         | action | keys | does |\n|---|---|---|\n",
    );
    for action in FinanceChart::KEYS {
        let keys: Vec<String> = action.keys.iter().map(|key| format!("`{key}`")).collect();
        let _ = writeln!(
            want,
            "| `{}` | {} | {} |",
            action.action,
            keys.join(", "),
            action.does
        );
    }
    want.push_str("<!-- /actions -->\n");
    let page = include_str!("../../../docs/charts/finance-chart.md");
    assert!(
        page.contains(&want),
        "docs/charts/finance-chart.md should hold:\n{want}"
    );
}

#[test]
fn the_edge_chart_s_page_lists_its_actions() {
    let mut want = String::from(
        "<!-- actions: EdgeChart -->\n`EdgeChart`'s actions, remapped in \
         `[keys.edgechart]` (see [Keys](../customize/app-config.md#keys)):\n\n\
         | action | keys | does |\n|---|---|---|\n",
    );
    for action in EdgeChart::KEYS {
        let keys: Vec<String> = action.keys.iter().map(|key| format!("`{key}`")).collect();
        let _ = writeln!(
            want,
            "| `{}` | {} | {} |",
            action.action,
            keys.join(", "),
            action.does
        );
    }
    want.push_str("<!-- /actions -->\n");
    let page = include_str!("../../../docs/charts/edge-chart.md");
    assert!(
        page.contains(&want),
        "docs/charts/edge-chart.md should hold:\n{want}"
    );
}
