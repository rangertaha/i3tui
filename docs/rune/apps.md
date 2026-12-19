# Apps in Rune

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

## Run one

```text
$ i3tui run app.rn             # run it
$ i3tui run --watch app.rn     # reload when the file changes
$ i3tui check app.rn           # compile and report errors, don't run
$ i3tui new myapp              # a starter app.rn and theme.toml
```

`i3tui` is a small program in the `i3tui-cli` crate. It's the Rust runner with every module and the Rune engine in it.

## Files

An app is one `.rn` file, or a folder with `main.rn` and other modules it `use`s:

```text
myapp/
  main.rn
  views/dashboard.rn
  theme.toml
  i3tui.toml        # name, modules to load, what it may touch
```

## Components

A component is a function `fn name(cx, props)` that returns an element. Props are any Rune value: an object, a tuple, a number.

```rune
fn stat(cx, props) {
    Card::new().title(props.label).variant(props.variant)
        .child(Text::new(`${props.value} ${props.unit}`).size(TextSize::Large))
}

fn dashboard(cx, _) {
    let cpu = cx.use_feed(feeds::cpu());
    Row::new()
        .child(Col::new(12).md(4).child(component(stat, #{ label: "CPU", value: cpu.latest(), unit: "%", variant: Variant::Info })))
}
```

## Hooks, events, data, FDC3

All the hooks work: `use_state`, `use_reducer`, `use_effect`, `use_memo`, `use_task` (async Rune functions run off the UI thread), `use_feed`, `use_tick`, `use_context`, `use_bus`, `use_persisted`, and the FDC3 ones. Callbacks are closures.

## Reload

On reload, components are matched by name and key. A component that's still there keeps its state; one that's gone is unmounted; a new one mounts. So you can change how a view looks without losing where you were.

## Mixing with Rust

A Rust app can open a Rune file as a component, and a Rune app can use components a Rust module registered, by name:

```rust,compile_fail
App::builder().module(Rune::file("views/report.rn"))
```

```rune
// in Rune
registered("orders_table", #{ account: "A-12" })
```
