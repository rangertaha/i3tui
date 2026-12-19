# Quick start

Build a small app in three steps.

## 1. A component

A component is a function that takes a context and props, and returns an element.

```rust
use i3tui::prelude::*;

fn hello(_cx: &mut Cx, name: &String) -> Element {
    Alert::new(format!("Hello, {name}")).variant(Variant::Info).into()
}
```

## 2. Run it

```rust,no_run
# use i3tui::prelude::*;
# fn hello(_cx: &mut Cx, name: &String) -> Element {
#     Alert::new(format!("Hello, {name}")).variant(Variant::Info).into()
# }
fn main() -> i3tui::Result<()> {
    App::builder()
        .root(component(hello, "you".to_owned()))
        .run()
}
```

`run` sets up the terminal, draws, waits for input and puts the terminal back when you quit, even after a panic. `Ctrl+C` and `q` quit by default, when nothing focused takes them.

## 3. Add state and a layout

:::{admonition} Not built yet
:class: planned
This step shows the API as designed. The code doesn't have it yet.
:::

```rust,compile_fail
# use i3tui::prelude::*;
fn todo(cx: &mut Cx, _: &()) -> Element {
    let items = cx.use_state(Vec::<String>::new);
    let draft = cx.use_state(String::new);

    Container::new()
        .child(Navbar::new().brand("Todo"))
        .child(
            Row::new()
                .child(Col::new(12).md(4).child(
                    Input::new()
                        .placeholder("New item")
                        .value(draft.get())
                        .on_change(move |text| draft.set(text))
                        .on_submit(move || {
                            items.update(|list| list.push(draft.get()));
                            draft.set(String::new());
                        }),
                ))
                .child(Col::new(12).md(8).child(
                    List::new(items.get().iter().map(Text::new)),
                )),
        )
        .into()
}
```

At 100 columns and wider the input sits left of the list. Below that, the input is on top. Tab moves between the input and the list.

## Next

- [How it fits together](how-it-fits.md)
- [Containers and components](../kernel/containers.md)
- [The grid](../layout/grid.md)
- [Examples](../examples/index.md)
