# Rune

You can write a whole i3tui app in [Rune](https://rune-rs.github.io), a small scripting language that looks like Rust, and you can extend any i3tui app with Rune plugins that add components, keys, themes and commands. No compiler, no rebuild: save the file and the app reloads it.

Rune support is the `i3tui-rune` crate, the `rune` feature (off by default). It's built on the same Rune sandbox imux uses, with the same limits.

```{toctree}
:maxdepth: 1

apps
plugins
api
limits
```

## A first app

```rune
// counter.rn
use i3tui::{App, Card, Row, Col, Text, Button, Variant};

fn counter(cx, props) {
    let count = cx.use_state(|| 0);
    Card::new()
        .title("Counter")
        .variant(Variant::Primary)
        .child(Row::new()
            .child(Col::new(12).md(6).child(Text::new(`Count ${count.get()}`)))
            .child(Col::new(12).md(6).child(
                Button::new("Add").on_press(|| count.update(|n| n + 1)))))
}

pub fn main() {
    App::new().root(counter, ()).run()
}
```

```text
$ i3tui run counter.rn
```

The builders, hooks and components are the same as in Rust, with the same names. A page in these docs that shows Rust code works in Rune with Rust's types left out.
