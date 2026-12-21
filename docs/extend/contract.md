# The component contract

Every component is used the same way: the same builder, the same names for
the same options, the same events for the same happenings. Knowing one
component, you know how to use them all, and a component can be written,
tested and changed on its own, against this page, without reading the
others. `tests/source_rules.rs` in `i3tui-components` checks the parts of
it a test can see.

## The builder

A component is a builder: `Name::new(..)` takes what it can't do without,
each option is a method taking `self` and giving it back, and it becomes an
[`Element`](../kernel/index.md) with `.into()`, so it nests in any other.

```rust
# use i3tui::components::Card;
# use i3tui::theme::Variant;
let card = Card::new().title("Disk").variant(Variant::Warning);
```

A component made of other components builds them the same way: the
contract holds all the way down.

## Options every component has

`key` and `hidden` come from one place (`common_options!`), so they can't
drift:

| Option | Means |
|---|---|
| `.key(k)` | keeps its state when its siblings move |
| `.hidden(bool)` | not drawn and takes no room, its state kept |

An option one of these names, wherever it's offered, means this and takes
this:

| Option | Takes | Means |
|---|---|---|
| `.variant(v)` | `Variant` | its colour: Primary, Success, Danger, … |
| `.border(b)` | `Border` | its outline |
| `.title(t)` | `impl Into<String>` | the words on its top border |
| `.id(id)` | `impl Into<String>` | what its events say they come from |
| `.disabled(bool)` | `bool` | drawn dimmed, takes no input |

## Events

An event is an `on_` method taking a closure. Its name says what
happened; what the closure gets is the component's own value (an index,
a string, a row's key, a date).

| Event | When | Gets |
|---|---|---|
| `on_press` | it's pressed: Enter, Space or a click | nothing |
| `on_change` | its value changed | the new value |
| `on_select` | its cursor moved onto an item | the item |
| `on_submit` | an item or value is confirmed: Enter, a double click | it |
| `on_choose` | several are chosen at once | them all |
| `on_open` | it opened or showed | what opened, if anything |
| `on_close` | it closed, was dismissed or hidden | why, if it says |
| `on_cancel` | the user gave up (Esc in a form, a stepper) | nothing |
| `on_error` | something it did failed | what went wrong |
| `on_copy` | it put something on the clipboard | the text |
| `on_key` | a key it doesn't use itself | the key |
| `on_event` | anything above, as one stream, for scripts and logs | the event |

Nothing else starts with `on_`: a setting is named for what it sets
(`overflow`, not `on_overflow`).

## Theming

A component takes its colours from the theme around it, never its own: in
`i3tui-components` through `Skin::of(cx)`, elsewhere through
[`use_theme`](../customize/theme.md). A `Variant` picks among the theme's
colours, not a colour of its own.

## Its own files

Each component has, beside its source (`src/NAME.rs`):

- its tests, `tests/NAME.rs`, which use it as it's built, the components
  it's made of included;
- a folder of examples, `examples/NAME/`, each running it alone, with the
  Makefile every folder has (`make` lists them, `make NAME` runs one,
  `make test` and `make check` test it);
- its page, `docs/components/NAME.md`.

`make component C=NAME` lints, tests and checks the pictures of that one
component in seconds. A fix inside a component it's made of is tested
with that one's tests and those of the components that use it.
